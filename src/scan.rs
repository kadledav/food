//! A scanned product as the pages show it: what it is, how much of it to
//! offer and how that suits the diet. Nothing is written.

use jiff::civil::Date;
use serde::Serialize;

use crate::allowance::{EnergyView, Left};
use crate::barcode::Barcode;
use crate::diet::Verdict;
use crate::error::AppError;
use crate::lookup::{Found, Miss};
use crate::nutrition::{Flags, Item, MAX_GRAMS, Origin, Unit, tenths};
use crate::overview::{Judge, PresentFat};
use crate::product::{Doubt, Needed, Product, is_called_prepared};
use crate::store::{FlagsFrom, Food, Store, When};

/// What people eat at once when the package has no more.
const SMALL_GRAMS: f64 = 250.0;
const SMALL_MILLILITRES: f64 = 500.0;
/// When nothing is known.
const USUAL: f64 = 100.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum State {
    Found,
    NotFound,
    Unavailable,
    Busy,
    Disabled,
    ShopCode,
}

#[derive(Debug, Serialize)]
pub struct Scan {
    code: Barcode,
    state: State,
    /// What happened and what to do about it.
    message: Option<String>,
    product: Option<ProductView>,
    amount: Option<Amount>,
    /// What would be written, unless something needed is missing.
    item: Option<Item>,
    /// Only with the diet, like `most`.
    verdict: Option<Verdict>,
    after: Option<Left>,
    /// The largest amount that still fits; `None` without a limit.
    most: Option<f64>,
    diet: Option<PresentFat>,
    energy: Option<EnergyView>,
}

#[derive(Debug, Serialize)]
struct ProductView {
    source: Origin,
    food: Option<Food>,
    name: String,
    brand: Option<String>,
    quantity: Option<String>,
    unit: Unit,
    per_100: Known,
    missing: Vec<Needed>,
    serving: Option<f64>,
    package: Option<f64>,
    flags: Option<Flags>,
    /// `None` when they are unknown.
    flags_from: Option<WhoseFlags>,
    doubts: Vec<DoubtView>,
    credit: Option<Credit>,
}

/// In 100 of the unit; `None` when nobody knows.
#[derive(Debug, Serialize)]
struct Known {
    kcal: Option<f64>,
    protein: Option<f64>,
    carbs: Option<f64>,
    fat: Option<f64>,
    fat_high: Option<f64>,
    fiber: Option<f64>,
    saturated_fat: Option<f64>,
    sugars: Option<f64>,
    salt: Option<f64>,
}

#[derive(Debug, Serialize)]
struct DoubtView {
    code: Doubt,
    message: &'static str,
}

/// What the licence of the data wants to be shown with them.
#[derive(Debug, Serialize)]
struct Credit {
    name: &'static str,
    url: String,
    licence: &'static str,
    licence_url: &'static str,
    fetched: Date,
}

#[derive(Debug, Serialize)]
struct Amount {
    value: f64,
    unit: Unit,
    from: Reason,
}

/// Why this amount.
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
enum Reason {
    Asked,
    Last,
    Serving,
    Package,
    Usual,
}

/// Sizes from the package.
#[derive(Debug, Clone, Copy, Default)]
struct Sizes {
    serving: Option<f64>,
    package: Option<f64>,
}

impl From<Miss> for State {
    fn from(miss: Miss) -> Self {
        match miss {
            Miss::NotFound => Self::NotFound,
            Miss::Unavailable => Self::Unavailable,
            Miss::Busy => Self::Busy,
            Miss::Disabled => Self::Disabled,
            Miss::ShopCode => Self::ShopCode,
        }
    }
}

fn message(miss: Miss) -> &'static str {
    match miss {
        Miss::NotFound => {
            "Tenhle kód Open Food Facts nezná. Opiš hodnoty z obalu nebo vyfoť tabulku, \
             příště už ho poznám."
        }
        Miss::Unavailable => {
            "Open Food Facts teď neodpovídá. Zkus to za chvíli, nebo opiš hodnoty z obalu."
        }
        Miss::Busy => {
            "Dotazů na Open Food Facts je teď moc. Zkus to za minutu, nebo opiš hodnoty z obalu."
        }
        Miss::Disabled => {
            "Hledání v Open Food Facts je na serveru vypnuté. Opiš hodnoty z obalu nebo vyfoť \
             tabulku, příště už kód poznám."
        }
        Miss::ShopCode => {
            "Tenhle kód vytiskl obchod jen pro tenhle kus, hodnoty podle něj najít nejde. Jídlo \
             vyfoť nebo popiš."
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(untagged)]
enum WhoseFlags {
    Asked(Asked),
    Known(FlagsFrom),
}

/// For this answer only.
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
enum Asked {
    Asked,
}

/// Flags to judge by, and who said them.
type KnownFlags = Option<(Flags, WhoseFlags)>;

impl ProductView {
    fn own(food: Food, sizes: Sizes, flags: KnownFlags) -> Self {
        let (flags, flags_from) = flags.unzip();
        let values = food.per_100;
        Self {
            source: Origin::OwnFood,
            name: food.name.clone(),
            brand: None,
            quantity: None,
            unit: food.unit,
            per_100: Known {
                kcal: Some(values.kcal),
                protein: Some(values.protein),
                carbs: Some(values.carbs),
                fat: Some(values.fat),
                fat_high: Some(values.fat_high),
                fiber: Some(values.fiber),
                saturated_fat: None,
                sugars: None,
                salt: None,
            },
            missing: Vec::new(),
            serving: sizes.serving,
            package: sizes.package,
            flags,
            flags_from,
            doubts: Vec::new(),
            credit: None,
            food: Some(food),
        }
    }

    fn open_food_facts(code: &Barcode, product: Product, fetched: Date, flags: KnownFlags) -> Self {
        let (flags, flags_from) = flags.unzip();
        let values = product.per_100;
        let doubts = product.doubts.iter().map(|doubt| DoubtView {
            code: *doubt,
            message: doubt.message(),
        });
        Self {
            source: Origin::OpenFoodFacts,
            food: None,
            name: product.title(code),
            unit: product.unit,
            per_100: Known {
                kcal: values.kcal,
                protein: values.protein,
                carbs: values.carbs,
                fat: values.fat,
                fat_high: values.fat_high,
                fiber: values.fiber,
                saturated_fat: values.saturated_fat,
                sugars: values.sugars,
                salt: values.salt,
            },
            missing: product.missing(),
            serving: product.serving,
            package: product.package,
            flags,
            flags_from,
            doubts: doubts.collect(),
            credit: Some(Credit {
                name: "Open Food Facts",
                url: format!("https://world.openfoodfacts.org/product/{code}"),
                licence: "ODbL 1.0",
                licence_url: "https://opendatacommons.org/licenses/odbl/1-0/",
                fetched,
            }),
            brand: product.brand,
            quantity: product.quantity,
        }
    }
}

/// What to offer first.
fn suggested(last: Option<f64>, sizes: Sizes, unit: Unit) -> (f64, Reason) {
    let small = match unit {
        Unit::G => SMALL_GRAMS,
        Unit::Ml => SMALL_MILLILITRES,
    };
    let package = sizes.package.filter(|package| *package <= small);
    let known = last.map(|amount| (amount, Reason::Last));
    known
        .or(sizes.serving.map(|amount| (amount, Reason::Serving)))
        .or(package.map(|amount| (amount, Reason::Package)))
        .unwrap_or((USUAL, Reason::Usual))
}

/// Sizes of the package of an own food, which has none itself. A bowl of soup
/// says nothing about the powder.
fn sizes(store: &Store, code: &Barcode, food: &Food) -> Result<Sizes, AppError> {
    let as_food = (food.unit, is_called_prepared(&food.name));
    let product = store.product(code)?.map(|known| known.product);
    let product = product.filter(|product| (product.unit, product.is_prepared()) == as_food);
    Ok(product.map_or_else(Sizes::default, |product| Sizes {
        serving: product.serving,
        package: product.package,
    }))
}

/// Who asks about which code, and for when.
pub struct Question<'a> {
    pub store: &'a Store,
    pub user: i64,
    pub code: Barcode,
    pub when: When,
    /// Without it an amount is suggested.
    pub amount: Option<f64>,
    /// Without them those are used that are known.
    pub flags: Option<Flags>,
}

/// Shows what was found and judges the amount of it. `date_of` tells the day
/// of a moment in seconds since 1970.
pub fn scan(
    question: Question<'_>,
    found: Result<Found, Miss>,
    date_of: impl Fn(i64) -> Result<Date, AppError>,
) -> Result<Scan, AppError> {
    let Question {
        store,
        user,
        code,
        when,
        amount: asked,
        flags: asked_flags,
    } = question;
    if asked.is_some_and(|amount| !(0.1..=MAX_GRAMS).contains(&amount)) {
        return Err(AppError::invalid(format!(
            "Množství musí být větší než 0 a nejvýš {MAX_GRAMS}."
        )));
    }
    let judge = Judge::new(store, user, when)?;
    let mut scan = Scan {
        code: code.clone(),
        state: State::Found,
        message: None,
        product: None,
        amount: None,
        item: None,
        verdict: None,
        after: None,
        most: None,
        diet: judge.diet(),
        energy: judge.energy(),
    };
    let found = match found {
        Ok(found) => found,
        Err(miss) => {
            scan.state = miss.into();
            scan.message = Some(message(miss).to_owned());
            return Ok(scan);
        }
    };
    let flags = match asked_flags {
        Some(flags) => Some((flags, WhoseFlags::Asked(Asked::Asked))),
        None => {
            let food = match &found {
                Found::OwnFood(food) => Some(food),
                Found::Product(_) => None,
            };
            let known = store.flags_by_code(user, &code, food)?;
            known.map(|(flags, from)| (flags, WhoseFlags::Known(from)))
        }
    };
    let view = match &found {
        Found::OwnFood(food) => ProductView::own(food.clone(), sizes(store, &code, food)?, flags),
        Found::Product(known) => {
            scan.message = known.product.what_is_missing();
            let fetched = date_of(known.fetched)?;
            ProductView::open_food_facts(&code, known.product.clone(), fetched, flags)
        }
    };
    let (value, from) = match asked {
        Some(amount) => (tenths(amount), Reason::Asked),
        None => {
            let sizes = Sizes {
                serving: view.serving,
                package: view.package,
            };
            let last = store.last_eaten(user, &code, view.unit)?;
            // A bowl of soup is no amount of the powder, nor the other way.
            let is_prepared = is_called_prepared(&view.name);
            let last = last.filter(|(name, _)| is_called_prepared(name) == is_prepared);
            suggested(last.map(|(_, amount)| amount), sizes, view.unit)
        }
    };
    scan.amount = Some(Amount {
        value,
        unit: view.unit,
        from,
    });
    let item = match &found {
        Found::OwnFood(food) => Some(food.portion_by(&code, value)?),
        Found::Product(known) if view.missing.is_empty() => {
            let item = known.product.item(&code, value);
            Some(item.map_err(AppError::Invalid)?)
        }
        Found::Product(_) => None,
    };
    if let Some(item) = item {
        let (verdict, after) = judge.food(&item.values, view.flags.as_ref());
        scan.verdict = if view.doubts.is_empty() {
            verdict
        } else {
            verdict.map(Verdict::doubted)
        };
        scan.after = Some(after);
        scan.most = view.per_100.fat_high.and_then(|fat| {
            // Rounded as an item is.
            judge.largest(|amount| tenths(fat * amount / 100.0), MAX_GRAMS)
        });
        scan.item = Some(item);
    }
    scan.product = Some(view);
    Ok(scan)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suggests_what_is_most_likely_eaten() {
        let sizes = |serving, package| Sizes { serving, package };
        for (last, sizes, unit, value) in [
            (Some(40.0), sizes(Some(30.0), Some(150.0)), Unit::G, 40.0),
            (None, sizes(Some(30.0), Some(150.0)), Unit::G, 30.0),
            (None, sizes(None, Some(150.0)), Unit::G, 150.0),
            (None, sizes(None, Some(500.0)), Unit::G, 100.0),
            (None, sizes(None, Some(500.0)), Unit::Ml, 500.0),
            (None, sizes(None, None), Unit::Ml, 100.0),
        ] {
            assert_eq!(suggested(last, sizes, unit).0, value, "{sizes:?}");
        }
    }
}
