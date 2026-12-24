//! Food whose package may not say how much fiber it has.

use jiff::civil::Date;
use rusqlite::params;

use super::Store;
use super::columns::Word;
use crate::error::AppError;

/// Something eaten with zero fiber that may only be unknown.
#[derive(Debug)]
pub struct SilentFood {
    pub date: Date,
    /// The same for the same product.
    pub key: String,
}

impl Store {
    /// Unknown fiber is stored as zero. It is known to be zero only when the
    /// product says so; an own food never tells. Few carbohydrates say nothing:
    /// flaxseed and psyllium have hardly any, as their fiber is not among them.
    pub fn silent_on_fiber(
        &self,
        user: i64,
        from: Date,
        to: Date,
    ) -> Result<Vec<SilentFood>, AppError> {
        Ok(self
            .db
            .prepare_cached(
                "SELECT DISTINCT entry.date, coalesce(item.code, item.name)
                 FROM entry JOIN item ON item.entry_id = entry.id
                    LEFT JOIN product ON product.code = item.code
                        AND item.source = 'open_food_facts'
                 WHERE entry.user_id = ?1 AND entry.date BETWEEN ?2 AND ?3
                    AND item.source IS NOT NULL AND item.fiber = 0
                    AND coalesce(product.data ->> '$.per_100.fiber' * item.grams / 100, 1) >= 0.05",
            )?
            .query_map(params![user, Word(from), Word(to)], |row| {
                Ok(SilentFood {
                    date: row.get::<_, Word<_>>(0)?.0,
                    key: row.get(1)?,
                })
            })?
            .collect::<Result<_, _>>()?)
    }
}
