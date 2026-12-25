//! What barcodes stand for: own foods of a user, then products of Open Food
//! Facts, which are kept apart and belong to nobody.

use rusqlite::{OptionalExtension, params};
use serde::Serialize;

use super::columns::{ITEM_END, ITEM_START, Json, VALUES, Word, read_item};
use super::{Food, Store};
use crate::barcode::Barcode;
use crate::details::Said;
use crate::error::AppError;
use crate::evident;
use crate::nutrition::{Flags, Item, Origin, Unit};
use crate::product::Product;

/// The oldest make room for new ones.
const MAX_PRODUCTS: u32 = 5000;
/// How many earlier items of a food are compared with one that claims to be
/// it too.
const EARLIER: u32 = 20;

/// The last ones of the same name and source, from the newest.
fn same_food() -> String {
    format!(
        "SELECT {ITEM_START}, {VALUES}, {ITEM_END} FROM item CROSS JOIN entry ON id = entry_id
         WHERE user_id = ?1 AND name = ?2 AND source = ?3 AND code IS ?4
         ORDER BY id DESC LIMIT ?5"
    )
}

/// The last ones with a code. CROSS makes SQLite begin with its few items: it
/// would go through all of the diary to spare itself the sorting.
const LAST_EATEN: &str = "SELECT name, grams FROM item CROSS JOIN entry ON id = entry_id
     WHERE code = ?2 AND user_id = ?1 AND unit = ?3
     ORDER BY date DESC, time DESC, id DESC LIMIT 1";
const LAST_FLAGS: &str = "SELECT flags FROM item CROSS JOIN entry ON id = entry_id
     WHERE code = ?2 AND user_id = ?1 AND flags_said
        AND (SELECT count(*) FROM item WHERE entry_id = id) = 1
     ORDER BY date DESC, time DESC, id DESC LIMIT 1";

/// A product as Open Food Facts had it.
#[derive(Debug, Clone)]
pub struct StoredProduct {
    pub product: Product,
    /// Both in seconds since 1970; `checked` also when nothing newer came.
    pub fetched: i64,
    pub checked: i64,
}

/// Who said which flags what a code stands for has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FlagsFrom {
    OwnFood,
    /// The user, in the last entry with nothing but this.
    Last,
    /// Nobody: what kind of product it is settles them.
    Product,
}

impl Store {
    pub fn product(&self, code: &Barcode) -> Result<Option<StoredProduct>, AppError> {
        Ok(self
            .db
            .prepare_cached("SELECT data, fetched, checked FROM product WHERE code = ?1")?
            .query_row([code.as_str()], |row| {
                Ok(StoredProduct {
                    product: row.get::<_, Json<_>>(0)?.0,
                    fetched: row.get(1)?,
                    checked: row.get(2)?,
                })
            })
            .optional()?)
    }

    /// To be run atomically.
    pub fn keep_product(
        &self,
        code: &Barcode,
        product: &Product,
        now: i64,
    ) -> Result<(), AppError> {
        self.db.execute(
            "INSERT OR REPLACE INTO product (code, fetched, checked, data) VALUES (?1, ?2, ?2, ?3)",
            params![code.as_str(), now, Json(product)],
        )?;
        self.db.execute(
            "DELETE FROM product WHERE code IN (
                SELECT code FROM product ORDER BY fetched DESC, code LIMIT -1 OFFSET ?1)",
            [MAX_PRODUCTS],
        )?;
        Ok(())
    }

    /// Newer values were asked for in vain.
    pub fn product_checked(&self, code: &Barcode, now: i64) -> Result<(), AppError> {
        self.db.execute(
            "UPDATE product SET checked = ?2 WHERE code = ?1",
            params![code.as_str(), now],
        )?;
        Ok(())
    }

    /// The own food with this code.
    pub fn food_by_code(&self, user: i64, code: &Barcode) -> Result<Option<Food>, AppError> {
        let food: Option<i64> = self
            .db
            .prepare_cached("SELECT food_id FROM food_code WHERE user_id = ?1 AND code = ?2")?
            .query_row(params![user, code.as_str()], |row| row.get(0))
            .optional()?;
        food.map(|food| self.food(user, food)).transpose()
    }

    /// What it was called and how much of it the user had the last time.
    pub fn last_eaten(
        &self,
        user: i64,
        code: &Barcode,
        unit: Unit,
    ) -> Result<Option<(String, f64)>, AppError> {
        Ok(self
            .db
            .prepare_cached(LAST_EATEN)?
            .query_row(params![user, code.as_str(), Word(unit)], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })
            .optional()?)
    }

    /// The flags of what the code stands for: those of `food`, the own food
    /// with this code, or else what the user said the last time, or what the
    /// product settles itself. An empty list is an answer too.
    pub fn flags_by_code(
        &self,
        user: i64,
        code: &Barcode,
        food: Option<&Food>,
    ) -> Result<Option<(Flags, FlagsFrom)>, AppError> {
        if let Some(flags) = food.and_then(|food| food.flags.clone()) {
            return Ok(Some((flags, FlagsFrom::OwnFood)));
        }
        // With more items nobody knows which of them the flags are about.
        let last: Option<Json<Flags>> = self
            .db
            .prepare_cached(LAST_FLAGS)?
            .query_row(params![user, code.as_str()], |row| row.get(0))
            .optional()?;
        if let Some(Json(flags)) = last {
            return Ok(Some((flags, FlagsFrom::Last)));
        }
        let known = self.product(code)?.map(|known| known.product);
        let flags = match food {
            // Another name of the same may say what the own one does not.
            Some(food) => {
                let brand = (known.as_ref()).and_then(|product| product.brand.as_deref());
                let brand = brand.unwrap_or_default();
                evident::flags_of_own(&food.name, brand, &food.per_100, food.unit)
                    .filter(|_| !known.as_ref().is_some_and(Product::is_open))
            }
            None => known.and_then(|product| product.settled_flags().cloned()),
        };
        Ok(flags.map(|flags| (flags, FlagsFrom::Product)))
    }

    /// So much of what the code stands for. Asks nobody outside.
    pub(super) fn portion_by_code(
        &self,
        user: i64,
        code: &Barcode,
        amount: f64,
    ) -> Result<(Item, Option<Flags>), AppError> {
        let food = self.food_by_code(user, code)?;
        let item = self.item_by_code(food.as_ref(), code, amount)?;
        let flags = self.flags_by_code(user, code, food.as_ref())?;
        Ok((item, flags.map(|(flags, _)| flags)))
    }

    /// `food` is the own food with this code.
    fn item_by_code(
        &self,
        food: Option<&Food>,
        code: &Barcode,
        amount: f64,
    ) -> Result<Item, AppError> {
        if let Some(food) = food {
            return food.portion_by(code, amount);
        }
        let known = self
            .product(code)?
            .ok_or_else(|| AppError::invalid("Tenhle čárový kód neznám. Nejdřív ho načti."))?;
        let item = known.product.item(code, amount);
        item.map_err(AppError::Invalid)
    }

    /// The item with the source it claims only when its values are really
    /// from there: now, or in something the user wrote before. Else somebody
    /// changed them, and they are nobody else's.
    pub(super) fn with_true_source(&self, user: i64, item: Item) -> Result<Item, AppError> {
        let is_same = |other: &Item| {
            (other.unit, other.source, &other.code) == (item.unit, item.source, &item.code)
                && item.is_surely_as(other)
        };
        let is_true = match (&item.source, &item.code) {
            (None, None) => return Ok(item),
            (Some(_), Some(code)) => {
                let food = self.food_by_code(user, code)?;
                let now = self.item_by_code(food.as_ref(), code, item.grams);
                now.is_ok_and(|now| is_same(&now)) || self.was_eaten(user, &item, is_same)?
            }
            (Some(Origin::OwnFood), None) => self.was_eaten(user, &item, is_same)?,
            _ => false,
        };
        Ok(if is_true {
            item
        } else {
            Item {
                source: None,
                code: None,
                ..item
            }
        })
    }

    /// The item with values counted from its food, when it is only another
    /// amount of one in `old`, or so many portions (`portion`) of what the food
    /// is now: twice as much of a rounded number would be twice as wrong. `None`
    /// when it is not, or when the food has other values than what was eaten.
    /// The item comes with what was said of its details and with its place.
    pub(super) fn another_amount(
        &self,
        user: i64,
        (item, said, place): (&Item, Said, usize),
        portion: Option<f64>,
        old: &[Item],
    ) -> Result<Option<Item>, AppError> {
        let says_nothing = item.source.is_none() && item.code.is_none();
        let is_from = |old: &&Item| {
            let is_same = (old.source, &old.code) == (item.source, &item.code);
            old.unit == item.unit
                && old.source.is_some()
                && (is_same || (says_nothing && old.name == item.name))
        };
        // Of more such the one in the same place goes first.
        let same_place = old.get(place).filter(is_from);
        let old: Vec<_> = old.iter().filter(is_from).collect();
        // Who changes the values of the same amount means it.
        if old.iter().any(|old| old.grams == item.grams) {
            return Ok(None);
        }
        let mut before = same_place.into_iter().chain(old);
        let before = before.find(|old| item.is_multiple_of(old));
        let origin = before.unwrap_or(item);
        let food = match (origin.source, &origin.code) {
            (Some(_), Some(code)) => self.food_by_code(user, code)?,
            (Some(Origin::OwnFood), None) => self.food_named(user, &origin.name)?,
            _ => return Ok(None),
        };
        let now = |grams: f64| {
            let now = match &origin.code {
                Some(code) => self.item_by_code(food.as_ref(), code, grams).ok(),
                None => food.as_ref().and_then(|food| food.portion(grams).ok()),
            };
            now.filter(|now| (now.unit, now.source) == (origin.unit, origin.source))
        };
        let is_still = |before: &Item| {
            now(before.grams).is_some_and(|now| now.values.agree_with(&before.values))
        };
        let is_part = |portion: f64| {
            let whole = now(item.grams / portion);
            portion != 1.0 && whole.is_some_and(|whole| item.is_multiple_of(&whole))
        };
        if !before.is_some_and(is_still) && !portion.is_some_and(is_part) {
            return Ok(None);
        }
        Ok(now(item.grams).map(|mut exact| {
            let known = before.map(|before| before.values.details);
            let details = &mut exact.values.details;
            *details = said.of_another_amount(item.values.details, known, *details);
            Item {
                name: item.name.clone(),
                ..exact
            }
        }))
    }

    fn was_eaten(
        &self,
        user: i64,
        item: &Item,
        is_same: impl Fn(&Item) -> bool,
    ) -> Result<bool, AppError> {
        let mut earlier = self.db.prepare_cached(&same_food())?;
        let code = item.code.as_ref().map(Barcode::as_str);
        let earlier = earlier.query_map(
            params![user, item.name, item.source.map(Word), code, EARLIER],
            read_item,
        )?;
        for earlier in earlier {
            if is_same(&earlier?) {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::product::Declared;

    /// How SQLite finds the rows of a query.
    fn plan(store: &Store, query: &str) -> String {
        let explained = format!("EXPLAIN QUERY PLAN {query}");
        let mut steps = store.db.prepare(&explained).expect("a query");
        let nothing = vec![rusqlite::types::Null; steps.parameter_count()];
        let steps = steps
            .query_map(rusqlite::params_from_iter(nothing), |row| {
                row.get::<_, String>(3)
            })
            .expect("a plan");
        let steps: Result<Vec<_>, _> = steps.collect();
        steps.expect("steps").join("\n")
    }

    #[test]
    fn nothing_goes_through_all_of_the_diary() {
        let store = Store::in_memory().expect("a store");
        for (query, index) in [
            (LAST_EATEN, "item_code (code=?)"),
            (LAST_FLAGS, "item_code (code=?)"),
            (&same_food(), "item_known (name=?)"),
        ] {
            let plan = plan(&store, query);
            let first = plan.lines().next().expect("a step");
            assert!(first.starts_with("SEARCH item USING"), "{plan}");
            assert!(first.ends_with(index), "{plan}");
            assert!(!plan.contains("entry_day"), "{plan}");
        }
    }

    #[test]
    fn the_oldest_products_make_room() {
        let store = Store::in_memory().expect("a store");
        let product = Product::new(Declared::default());
        let code = |number: u32| {
            let digits = format!("859{number:09}");
            let mut codes = (0..10).filter_map(|check| format!("{digits}{check}").parse().ok());
            codes.next().expect("one check digit is right")
        };
        let keep = |number| {
            let kept = store.keep_product(&code(number), &product, i64::from(number));
            kept.expect("kept");
        };
        store
            .atomically(|_| {
                (0..=MAX_PRODUCTS).for_each(keep);
                Ok(())
            })
            .expect("kept");
        let is_there = |number| store.product(&code(number)).expect("a store").is_some();
        assert_eq!([0, 1, MAX_PRODUCTS].map(is_there), [false, true, true]);
    }
}
