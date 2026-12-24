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
    /// So much of it may be there at most, in grams.
    pub hides: f64,
}

impl Store {
    /// Unknown fiber is stored as zero. It is known to be zero only when the
    /// product says so; an own food never tells. What is not fat, protein or
    /// carbohydrates may be fiber: a spoon of oil hides none, but flaxseed and
    /// psyllium a lot, as fiber is not among the carbohydrates on a package.
    /// In no order, one for each day and product.
    pub fn each_silent_on_fiber(
        &self,
        user: i64,
        from: Date,
        to: Date,
        mut with: impl FnMut(SilentFood),
    ) -> Result<(), AppError> {
        let mut foods = self.db.prepare_cached(
            "SELECT entry.date, coalesce(item.code, item.name) AS food,
                    sum(max(item.grams - item.fat - item.carbs - item.protein, 0))
                 FROM entry JOIN item ON item.entry_id = entry.id
                    LEFT JOIN product ON product.code = item.code
                        AND item.source = 'open_food_facts'
                 WHERE entry.user_id = ?1 AND entry.date BETWEEN ?2 AND ?3
                    AND item.source IS NOT NULL AND item.fiber = 0
                    AND coalesce(product.data ->> '$.per_100.fiber' * item.grams / 100, 1) >= 0.05
                 GROUP BY entry.date, food",
        )?;
        let foods = foods.query_map(params![user, Word(from), Word(to)], |row| {
            Ok(SilentFood {
                date: row.get::<_, Word<_>>(0)?.0,
                key: row.get(1)?,
                hides: row.get(2)?,
            })
        })?;
        for food in foods {
            with(food?);
        }
        Ok(())
    }
}
