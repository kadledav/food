//! Photos that belong to requests to the model.

use rusqlite::{MAIN_DB, OptionalExtension, params};

use super::Store;
use crate::error::AppError;
use crate::photo::{Photo, Size};

/// A stored photo without its content.
#[derive(Debug)]
pub struct StoredPhoto {
    pub version: String,
    pub bytes: usize,
}

impl Size {
    fn column(self) -> &'static str {
        match self {
            Self::Small => "small",
            Self::Large => "large",
        }
    }
}

impl Store {
    pub(super) fn add_photo(&self, id: i64, photo: &Photo, now: i64) -> Result<(), AppError> {
        self.db.execute(
            "INSERT INTO photo (analysis_id, version, created, small, large)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, photo.version(), now, photo.small, photo.large],
        )?;
        Ok(())
    }

    pub(super) fn photo_to_send(&self, id: i64) -> Result<Option<Vec<u8>>, AppError> {
        Ok(self
            .db
            .query_row(
                "SELECT coalesce(large, small) FROM photo WHERE analysis_id = ?1",
                [id],
                |row| row.get(0),
            )
            .optional()?)
    }

    pub fn photo(&self, user: i64, id: i64, size: Size) -> Result<StoredPhoto, AppError> {
        let column = size.column();
        self.db
            .prepare_cached(&format!(
                "SELECT version, length({column}) FROM photo JOIN analysis ON id = analysis_id
                 WHERE id = ?1 AND user_id = ?2 AND {column} IS NOT NULL"
            ))?
            .query_row([id, user], |row| {
                Ok(StoredPhoto {
                    version: row.get(0)?,
                    bytes: row.get::<_, u32>(1)? as usize,
                })
            })
            .optional()?
            .ok_or(AppError::NotFound)
    }

    /// The part of a photo that begins at `start` and is at most `limit` long.
    pub fn photo_part(
        &self,
        user: i64,
        id: i64,
        size: Size,
        start: usize,
        limit: usize,
    ) -> Result<Vec<u8>, AppError> {
        let stored = self.photo(user, id, size)?;
        let mut part = vec![0; limit.min(stored.bytes.saturating_sub(start))];
        self.db
            .blob_open(MAIN_DB, "photo", size.column(), id, true)?
            .read_at_exact(&mut part, start)?;
        Ok(part)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::estimate::Task;
    use crate::store::{Budget, Input};

    #[test]
    fn what_is_shown_about_a_photo_does_not_read_it() {
        let file = format!("food-photo-{}.sqlite", std::process::id());
        let path = std::env::temp_dir().join(file);
        let input = Input {
            note: String::new(),
            photo: Some(Photo {
                small: vec![7; 10],
                large: vec![0xAB; 50_000],
            }),
        };
        let budget = Budget {
            day: jiff::civil::Date::constant(2026, 3, 1),
            limit: 1,
        };
        let store = Store::open(&path).expect("a store");
        let user = store.add_first_admin("eva", "-", 0).expect("a user");
        let id = store
            .add_analysis(user, Task::Meal, &input, budget, 0)
            .expect("an analysis");
        drop(store);

        // Nothing leads to the rest of the photo any more: it goes on in
        // pages that begin with the number of the next one.
        let mut bytes = std::fs::read(&path).expect("the database");
        let page = usize::from(u16::from_be_bytes([bytes[16], bytes[17]]));
        for page in bytes.chunks_mut(page) {
            if page[4..].iter().all(|byte| *byte == 0xAB) {
                page[..4].fill(0xFF);
            }
        }
        std::fs::write(&path, bytes).expect("damaged");
        let store = Store::open(&path).expect("a store");
        assert!(store.photo_to_send(id).is_err(), "it is damaged");
        let view = store.analysis(id).expect("what is known about it");
        let view = serde_json::to_string(&view).expect("JSON");
        assert!(view.contains("\"large\":true"), "{view}");
        let photo = store.photo(user, id, Size::Large).expect("its size");
        assert_eq!(photo.bytes, 50_000);
        drop(store);
        for end in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{end}", path.display()));
        }
    }
}
