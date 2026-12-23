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
