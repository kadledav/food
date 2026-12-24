//! How values of the app are written in columns.

use rusqlite::Row;
use rusqlite::types::{FromSql, FromSqlError, FromSqlResult, ToSql, ToSqlOutput, ValueRef};
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::details::{Details, Part};
use crate::nutrition::{Item, Values};

/// A value that serializes to a string, stored as that string: words, dates,
/// times.
pub struct Word<T>(pub T);

/// Anything else, stored as JSON.
pub struct Json<T>(pub T);

fn failed(error: serde_json::Error) -> rusqlite::Error {
    rusqlite::Error::ToSqlConversionFailure(error.into())
}

impl<T: Serialize> ToSql for Word<T> {
    fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
        match serde_json::to_value(&self.0).map_err(failed)? {
            serde_json::Value::String(word) => Ok(word.into()),
            other => Err(rusqlite::Error::ToSqlConversionFailure(
                format!("{other} is not a word").into(),
            )),
        }
    }
}

impl<T: DeserializeOwned> FromSql for Word<T> {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        let word = value.as_str()?.to_owned();
        serde_json::from_value(word.into())
            .map(Self)
            .map_err(FromSqlError::other)
    }
}

impl<T: Serialize> ToSql for Json<T> {
    fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
        Ok(serde_json::to_string(&self.0).map_err(failed)?.into())
    }
}

impl<T: DeserializeOwned> FromSql for Json<T> {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        serde_json::from_str(value.as_str()?)
            .map(Self)
            .map_err(FromSqlError::other)
    }
}

/// The columns that `read_values` reads.
pub const VALUES: &str = "kcal, protein, carbs, fat, fat_high, fiber, saturated_fat, sugars, salt";

pub fn read_values(row: &Row<'_>, first: usize) -> rusqlite::Result<Values> {
    Ok(Values {
        kcal: row.get(first)?,
        protein: row.get(first + 1)?,
        carbs: row.get(first + 2)?,
        fat: row.get(first + 3)?,
        fat_high: row.get(first + 4)?,
        fiber: row.get(first + 5)?,
        details: Details {
            saturated_fat: row.get::<_, Option<f64>>(first + 6)?.into(),
            sugars: row.get::<_, Option<f64>>(first + 7)?.into(),
            salt: row.get::<_, Option<f64>>(first + 8)?.into(),
        },
    })
}

/// What `read_sums` reads: sums of `VALUES` over items, and of those that may
/// be unknown how many are known. Without an item it is nothing at all.
pub const SUMS: &str = "total(kcal), total(protein), total(carbs), total(fat), total(fat_high),
    total(fiber), total(saturated_fat), total(sugars), total(salt),
    count(saturated_fat) = count(kcal), count(sugars) = count(kcal), count(salt) = count(kcal)";
/// How many columns that is.
pub const SUM_COLUMNS: usize = 12;

pub fn read_sums(row: &Row<'_>, first: usize) -> rusqlite::Result<Values> {
    let part = |at: usize| -> rusqlite::Result<Part> {
        let (known, is_all) = (row.get(first + at)?, row.get(first + at + 3)?);
        Ok(Part::of_sum(known, is_all))
    };
    let details = Details {
        saturated_fat: part(6)?,
        sugars: part(7)?,
        salt: part(8)?,
    };
    Ok(Values {
        details,
        ..read_values(row, first)?
    }
    .rounded())
}

/// The columns of an item before and after its `VALUES`, as `read_item` reads
/// them.
pub const ITEM_START: &str = "name, grams";
pub const ITEM_END: &str = "unit, source, code, added";
/// How many columns `read_item` reads.
pub const ITEM_COLUMNS: usize = 15;

pub fn read_item(row: &Row<'_>) -> rusqlite::Result<Item> {
    Ok(Item {
        name: row.get(0)?,
        grams: row.get(1)?,
        values: read_values(row, 2)?,
        unit: row.get::<_, Word<_>>(11)?.0,
        source: row
            .get::<_, Option<Word<_>>>(12)?
            .map(|Word(source)| source),
        code: row.get::<_, Option<Word<_>>>(13)?.map(|Word(code)| code),
        added: row.get(14)?,
    })
}
