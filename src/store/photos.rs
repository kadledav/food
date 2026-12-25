//! Photos that belong to requests to the model.

use rusqlite::{MAIN_DB, OptionalExtension, Row, params};
use serde::Serialize;

use super::Store;
use crate::error::AppError;
use crate::photo::{Photo, Size};

/// Where photos are: the first one of each analysis in a table by its id, the
/// others, which only a meal has, in one of their own.
const FIRST: &str = "photo";
const FURTHER: &str = "further_photo";

/// How large all photos of a table are.
fn bytes_of(table: &str) -> String {
    format!("SELECT coalesce(sum(length(small) + coalesce(length(large), 0)), 0) FROM {table}")
}

/// What is known about a photo without reading it.
#[derive(Debug, Serialize)]
pub struct PhotoView {
    /// Of its analysis; the version tells the photos of one apart.
    id: i64,
    version: String,
    /// Large photos are deleted after some time.
    pub(super) large: bool,
}

impl PhotoView {
    /// From the version and whether the large one is there. `None` for an
    /// analysis without a photo.
    pub(super) fn read(row: &Row<'_>, id: i64, at: usize) -> rusqlite::Result<Option<Self>> {
        let large = row.get(at + 1)?;
        let version = row.get::<_, Option<String>>(at)?;
        Ok(version.map(|version| Self { id, version, large }))
    }
}

/// A stored photo without its content.
#[derive(Debug)]
pub struct StoredPhoto {
    pub bytes: usize,
    table: &'static str,
    row: i64,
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
    /// Stores the photos of a new analysis in their order. The same one twice
    /// says nothing more, so it is there once.
    pub(super) fn add_photos(&self, id: i64, photos: &[Photo], now: i64) -> Result<(), AppError> {
        let Some((first, further)) = photos.split_first() else {
            return Ok(());
        };
        let version = first.version();
        self.db.execute(
            "INSERT INTO photo (analysis_id, version, created, small, large)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, version, now, first.small, first.large],
        )?;
        for (position, photo) in (2_i64..).zip(further) {
            let another = photo.version();
            if another == version {
                continue;
            }
            self.db.execute(
                "INSERT INTO further_photo (analysis_id, position, version, created, small, large)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT (analysis_id, version) DO NOTHING",
                params![id, position, another, now, photo.small, photo.large],
            )?;
        }
        Ok(())
    }

    /// All photos of an analysis in their order.
    pub(super) fn photos_to_send(&self, id: i64) -> Result<Vec<Vec<u8>>, AppError> {
        let photos = self
            .db
            .prepare_cached(
                "SELECT 1 AS position, coalesce(large, small) FROM photo WHERE analysis_id = ?1
                 UNION ALL
                 SELECT position, coalesce(large, small) FROM further_photo WHERE analysis_id = ?1
                 ORDER BY position",
            )?
            .query_map([id], |row| row.get(1))?
            .collect::<Result<_, _>>()?;
        Ok(photos)
    }

    /// Those after the first one.
    pub(super) fn further_photos(&self, id: i64) -> Result<Vec<PhotoView>, AppError> {
        let photos = self
            .db
            // `large IS NOT NULL` would read all of the photo here.
            .prepare_cached(
                "SELECT version, typeof(large) <> 'null' FROM further_photo
                 WHERE analysis_id = ?1 ORDER BY position",
            )?
            .query_map([id], |row| PhotoView::read(row, id, 0))?
            .filter_map(Result::transpose)
            .collect::<Result<_, _>>()?;
        Ok(photos)
    }

    /// How many of them a user stored since then.
    pub(super) fn count_further_photos(&self, user: i64, since: i64) -> Result<u32, AppError> {
        Ok(self.db.query_row(
            "SELECT count(*) FROM analysis JOIN further_photo ON analysis_id = analysis.id
             WHERE user_id = ?1 AND queued > ?2",
            [user, since],
            |row| row.get(0),
        )?)
    }

    /// Of those from before that time only the thumbnails stay.
    pub(super) fn forget_large_photos(&self, before: i64) -> Result<(), AppError> {
        for table in [FIRST, FURTHER] {
            let forget =
                format!("UPDATE {table} SET large = NULL WHERE created < ?1 AND large IS NOT NULL");
            self.db.execute(&forget, [before])?;
        }
        Ok(())
    }

    /// How large all photos are, in bytes. From the indexes: reading the photos
    /// themselves would take long.
    pub fn photo_bytes(&self) -> Result<i64, AppError> {
        [FIRST, FURTHER].into_iter().try_fold(0, |sum, table| {
            let bytes: i64 = self.db.query_row(&bytes_of(table), [], |row| row.get(0))?;
            Ok(sum + bytes)
        })
    }

    /// The photo of this version of the analysis `id`.
    pub fn photo(
        &self,
        user: i64,
        id: i64,
        version: &str,
        size: Size,
    ) -> Result<StoredPhoto, AppError> {
        let column = size.column();
        for (table, key) in [(FIRST, "analysis_id"), (FURTHER, "id")] {
            let found = self
                .db
                .prepare_cached(&format!(
                    "SELECT photo.{key}, length({column}) FROM {table} AS photo
                     JOIN analysis ON analysis.id = analysis_id
                     WHERE analysis_id = ?1 AND user_id = ?2 AND version = ?3
                        AND {column} IS NOT NULL"
                ))?
                .query_row(params![id, user, version], |row| {
                    Ok(StoredPhoto {
                        row: row.get(0)?,
                        bytes: row.get::<_, u32>(1)? as usize,
                        table,
                    })
                })
                .optional()?;
            if let Some(photo) = found {
                return Ok(photo);
            }
        }
        Err(AppError::NotFound)
    }

    /// The part of a photo that begins at `start` and is at most `limit` long.
    pub fn photo_part(
        &self,
        user: i64,
        id: i64,
        version: &str,
        size: Size,
        start: usize,
        limit: usize,
    ) -> Result<Vec<u8>, AppError> {
        let stored = self.photo(user, id, version, size)?;
        let mut part = vec![0; limit.min(stored.bytes.saturating_sub(start))];
        self.db
            .blob_open(MAIN_DB, stored.table, size.column(), stored.row, true)?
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
    fn the_size_of_all_photos_reads_only_indexes() {
        let store = Store::in_memory().expect("a store");
        for table in [FIRST, FURTHER] {
            let bytes = store.plan(&bytes_of(table));
            assert!(bytes.contains("USING COVERING INDEX"), "{bytes}");
        }
    }

    #[test]
    fn what_is_shown_about_a_photo_does_not_read_it() {
        let file = format!("food-photo-{}.sqlite", std::process::id());
        let path = std::env::temp_dir().join(file);
        let photo = |seed| Photo {
            small: vec![seed; 10],
            large: vec![0xAB; 50_000],
        };
        let input = Input {
            note: String::new(),
            photos: vec![photo(7), photo(8)],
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
        assert!(store.photos_to_send(id).is_err(), "it is damaged");
        let view = store.analysis(id).expect("what is known about it");
        let view = serde_json::to_string(&view).expect("JSON");
        assert_eq!(view.matches("\"large\":true").count(), 2, "{view}");
        for seed in [7, 8] {
            let version = photo(seed).version();
            let photo = store.photo(user, id, &version, Size::Large);
            assert_eq!(photo.expect("its size").bytes, 50_000);
        }
        drop(store);
        for end in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{end}", path.display()));
        }
    }
}
