//! A product as its package describes it, and what of that can be believed.
//! Other people typed the values in, so they may be wrong or missing.

use serde::{Deserialize, Serialize};

use crate::barcode::Barcode;
use crate::nutrition::{Item, MAX_GRAMS, MAX_NAME_CHARS, Origin, RawValues, Unit, tenths};
use crate::text::{tidy, tidy_within};

/// In 100 of the unit; `None` is not zero but unknown.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Nutrients {
    pub kcal: Option<f64>,
    pub protein: Option<f64>,
    pub carbs: Option<f64>,
    pub fat: Option<f64>,
    pub fiber: Option<f64>,
    pub saturated_fat: Option<f64>,
    pub sugars: Option<f64>,
    pub salt: Option<f64>,
}

/// Why values may be wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Doubt {
    Impossible,
    KjAsKcal,
    Energy,
    Parts,
    PerServing,
    Prepared,
    Empty,
}

/// Values without which nothing can be computed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Needed {
    Kcal,
    Protein,
    Carbs,
    Fat,
}

/// A product as it was typed in, before anybody looked at it.
#[derive(Debug, Clone, Default)]
pub struct Declared {
    pub name: String,
    pub brand: String,
    pub quantity: String,
    pub unit: Unit,
    pub per_100: Nutrients,
    /// Counts without kcal, else it can only confirm them.
    pub kj: Option<f64>,
    pub serving: Option<f64>,
    pub package: Option<f64>,
    /// The same values are given for a serving of another size.
    pub same_in_serving: bool,
    /// The values are of the food as it is prepared.
    pub prepared: bool,
}

/// What is kept of it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Product {
    /// May be empty.
    name: String,
    pub brand: Option<String>,
    pub quantity: Option<String>,
    pub unit: Unit,
    pub per_100: Nutrients,
    pub serving: Option<f64>,
    pub package: Option<f64>,
    pub doubts: Vec<Doubt>,
}

const KJ_IN_KCAL: f64 = 4.184;
/// Pure fat has 900 kcal.
const MAX_KCAL: f64 = 950.0;
/// Rounding on labels, in grams.
const ROUNDING: f64 = 0.5;

impl Doubt {
    pub fn message(self) -> &'static str {
        match self {
            Self::Impossible => "Některá hodnota nebyla možná, proto tu chybí.",
            Self::KjAsKcal => "Energie byla nejspíš v kJ místo v kcal, je přepočítaná.",
            Self::Energy => {
                "Energie nesedí k živinám. U alkoholu a sladidel to tak být může, jinak je něco špatně."
            }
            Self::Parts => "Nasycených tuků nebo cukrů je víc než všech tuků nebo sacharidů.",
            Self::PerServing => "Porce i 100 g mají stejné hodnoty, jedno z toho je špatně.",
            Self::Prepared => "Hodnoty jsou pro připravené jídlo, ne pro to, co je v obalu.",
            Self::Empty => "Všechny hodnoty jsou nulové, možná je nikdo nevyplnil.",
        }
    }
}

impl Needed {
    pub fn czech(self) -> &'static str {
        match self {
            Self::Kcal => "energie",
            Self::Protein => "bílkoviny",
            Self::Carbs => "sacharidy",
            Self::Fat => "tuk",
        }
    }
}

impl Nutrients {
    /// Energy that the nutrients have, when all are known.
    fn energy(&self) -> Option<f64> {
        let certain = self.protein? * 4.0 + self.carbs? * 4.0 + self.fat? * 9.0;
        Some(certain + self.fiber.unwrap_or(0.0) * 2.0)
    }

    /// Throws away what no food can have. Returns whether there was any.
    fn drop_impossible(&mut self) -> bool {
        let mut dropped = false;
        let mut check = |value: &mut Option<f64>, most: f64| {
            // NaN is in no range.
            if value.is_some_and(|value| !(0.0..=most).contains(&value)) {
                *value = None;
                dropped = true;
            }
        };
        check(&mut self.kcal, MAX_KCAL);
        for part in [
            &mut self.protein,
            &mut self.carbs,
            &mut self.fat,
            &mut self.fiber,
            &mut self.saturated_fat,
            &mut self.sugars,
            &mut self.salt,
        ] {
            check(part, 100.0 + ROUNDING);
        }
        let known = [self.protein, self.carbs, self.fat].into_iter().flatten();
        if known.sum::<f64>() > 105.0 {
            // Nobody knows which of them it is.
            (self.protein, self.carbs, self.fat) = (None, None, None);
            dropped = true;
        }
        dropped
    }

    fn rounded(self) -> Self {
        let tenth = |value: Option<f64>| value.map(|grams| tenths(grams).min(100.0));
        Self {
            kcal: self.kcal.map(f64::round),
            protein: tenth(self.protein),
            carbs: tenth(self.carbs),
            fat: tenth(self.fat),
            fiber: tenth(self.fiber),
            saturated_fat: tenth(self.saturated_fat),
            sugars: tenth(self.sugars),
            salt: self.salt.map(|salt| (salt * 100.0).round() / 100.0),
        }
    }
}

/// The energy in kcal, when it was given in kJ by mistake: the nutrients tell
/// which of the two it is. Not in a drink, where alcohol has energy too.
fn kj_as_kcal(declared: &Declared) -> Option<f64> {
    let kcal = declared.per_100.kcal?;
    let energy = declared.per_100.energy()?;
    let confirmed = |kj: f64| (kj / KJ_IN_KCAL - kcal).abs() <= kcal * 0.1;
    let mistaken = declared.unit == Unit::G
        && energy >= 40.0
        && (3.4..=5.0).contains(&(kcal / energy))
        && !declared.kj.is_some_and(confirmed);
    mistaken.then_some(kcal / KJ_IN_KCAL)
}

fn is_over(part: Option<f64>, whole: Option<f64>) -> bool {
    part.zip(whole)
        .is_some_and(|(part, whole)| part > whole + ROUNDING)
}

/// A text of a package, if it says anything.
fn text(text: &str) -> Option<String> {
    Some(tidy_within(text, MAX_NAME_CHARS)).filter(|text| !text.is_empty())
}

impl Product {
    /// Keeps what can be true and says what may not be.
    pub fn new(declared: Declared) -> Self {
        let mut doubts = Vec::new();
        let mut per_100 = declared.per_100;
        per_100.kcal = per_100.kcal.or(declared.kj.map(|kj| kj / KJ_IN_KCAL));
        if let Some(kcal) = kj_as_kcal(&declared) {
            per_100.kcal = Some(kcal);
            doubts.push(Doubt::KjAsKcal);
        }
        if per_100.drop_impossible() {
            doubts.push(Doubt::Impossible);
        }
        if let Some((kcal, energy)) = per_100.kcal.zip(per_100.energy())
            && (kcal - energy).abs() > f64::max(30.0, kcal.max(energy) * 0.2)
        {
            doubts.push(Doubt::Energy);
        }
        if is_over(per_100.saturated_fat, per_100.fat) || is_over(per_100.sugars, per_100.carbs) {
            doubts.push(Doubt::Parts);
        }
        if declared.same_in_serving {
            doubts.push(Doubt::PerServing);
        }
        if declared.prepared {
            doubts.push(Doubt::Prepared);
        }
        // Water has nothing in it, but it is measured in millilitres.
        let nothing = per_100.kcal == Some(0.0) && per_100.energy() == Some(0.0);
        if nothing && declared.unit == Unit::G {
            doubts.push(Doubt::Empty);
        }
        let size = |size: Option<f64>| size.filter(|size| (1.0..=MAX_GRAMS).contains(size));
        let package = size(declared.package);
        let serving = size(declared.serving);
        Self {
            name: tidy(&declared.name),
            brand: text(declared.brand.split(',').next().unwrap_or_default()),
            quantity: text(&declared.quantity),
            unit: declared.unit,
            per_100: per_100.rounded(),
            serving: serving
                .filter(|serving| package.is_none_or(|package| *serving <= package))
                .map(tenths),
            package: package.map(tenths),
            doubts,
        }
    }

    /// The name with the brand, unless that is in it: two yogurts of the same
    /// name are not the same food.
    pub fn title(&self, code: &Barcode) -> String {
        let plain = |text: &str| -> String {
            let letters = text.chars().filter(|letter| letter.is_alphanumeric());
            letters.flat_map(char::to_lowercase).collect()
        };
        let title = match &self.brand {
            Some(brand) if self.name.is_empty() => brand.clone(),
            Some(brand) if !plain(&self.name).contains(&plain(brand)) => {
                format!("{}, {brand}", self.name)
            }
            _ if self.name.is_empty() => format!("Výrobek {code}"),
            _ => self.name.clone(),
        };
        tidy_within(&title, MAX_NAME_CHARS)
    }

    pub fn missing(&self) -> Vec<Needed> {
        let values = &self.per_100;
        [
            (Needed::Kcal, values.kcal),
            (Needed::Protein, values.protein),
            (Needed::Carbs, values.carbs),
            (Needed::Fat, values.fat),
        ]
        .into_iter()
        .filter_map(|(needed, value)| value.is_none().then_some(needed))
        .collect()
    }

    /// So much of it, or a Czech sentence that says what is missing.
    pub fn item(&self, code: &Barcode, amount: f64) -> Result<Item, String> {
        let values = &self.per_100;
        let known = (values.kcal, values.protein, values.carbs, values.fat);
        let (Some(kcal), Some(protein), Some(carbs), Some(fat)) = known else {
            return Err(self.what_is_missing().unwrap_or_default());
        };
        let part = |per_100: f64| per_100 * amount / 100.0;
        let values = RawValues {
            kcal: part(kcal),
            protein: part(protein),
            carbs: part(carbs),
            fat: part(fat),
            fat_high: None,
            fiber: part(values.fiber.unwrap_or(0.0)),
        };
        Ok(Item {
            unit: self.unit,
            source: Some(Origin::OpenFoodFacts),
            code: Some(code.clone()),
            ..Item::checked(&self.title(code), amount, &values)?
        })
    }

    /// A Czech sentence, `None` when nothing is.
    pub fn what_is_missing(&self) -> Option<String> {
        let names: Vec<_> = self.missing().into_iter().map(Needed::czech).collect();
        let (last, others) = names.split_last()?;
        let names = if others.is_empty() {
            (*last).to_owned()
        } else {
            format!("{} a {last}", others.join(", "))
        };
        Some(format!(
            "V Open Food Facts chybí {names}. Doplň to podle obalu."
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn yogurt() -> Declared {
        Declared {
            name: "Bílý jogurt".to_owned(),
            brand: "Luční, Jiná".to_owned(),
            per_100: Nutrients {
                kcal: Some(66.0),
                protein: Some(4.1),
                carbs: Some(5.2),
                fat: Some(3.0),
                ..Nutrients::default()
            },
            ..Declared::default()
        }
    }

    fn with(change: impl FnOnce(&mut Declared)) -> Product {
        let mut declared = yogurt();
        change(&mut declared);
        Product::new(declared)
    }

    fn code() -> Barcode {
        "4006381333931".parse().expect("a code")
    }

    #[test]
    fn good_values_raise_no_doubt() {
        let yogurt = with(|_| {});
        assert_eq!(yogurt.doubts, []);
        assert_eq!(yogurt.missing(), []);
        assert_eq!(yogurt.title(&code()), "Bílý jogurt, Luční");
        let item = yogurt.item(&code(), 150.0).expect("an item");
        assert_eq!((item.values.kcal, item.values.fat), (99.0, 4.5));
        assert_eq!(item.source, Some(Origin::OpenFoodFacts));
        // Water.
        let water = with(|water| {
            let zero = Some(0.0);
            water.unit = Unit::Ml;
            water.per_100 = Nutrients {
                kcal: zero,
                protein: zero,
                carbs: zero,
                fat: zero,
                ..Nutrients::default()
            };
        });
        assert_eq!(water.doubts, []);
    }

    #[test]
    fn what_is_missing_stays_missing() {
        let product = with(|product| product.per_100.fat = None);
        assert_eq!(product.missing(), [Needed::Fat]);
        assert_eq!(
            product.item(&code(), 100.0).expect_err("no fat"),
            "V Open Food Facts chybí tuk. Doplň to podle obalu."
        );
        let product = with(|product| product.per_100 = Nutrients::default());
        assert_eq!(
            product.what_is_missing().as_deref(),
            Some(
                "V Open Food Facts chybí energie, bílkoviny, sacharidy a tuk. Doplň to podle obalu."
            )
        );
        assert_eq!(product.doubts, []);
        // Energy only in kJ is energy.
        let product = with(|product| (product.per_100.kcal, product.kj) = (None, Some(276.0)));
        assert_eq!((product.per_100.kcal, product.doubts), (Some(66.0), vec![]));
    }

    #[test]
    fn nonsense_is_doubted() {
        type Change = fn(&mut Declared);
        let cases: [(Change, &[Doubt]); 10] = [
            (|p| p.per_100.fat = Some(300.0), &[Doubt::Impossible]),
            (|p| p.per_100.fat = Some(-1.0), &[Doubt::Impossible]),
            (|p| p.per_100.fat = Some(f64::NAN), &[Doubt::Impossible]),
            (|p| p.per_100.carbs = Some(99.0), &[Doubt::Impossible]),
            (|p| p.per_100.kcal = Some(276.0), &[Doubt::KjAsKcal]),
            (|p| p.per_100.kcal = Some(160.0), &[Doubt::Energy]),
            (|p| p.per_100.saturated_fat = Some(5.0), &[Doubt::Parts]),
            (|p| p.per_100.sugars = Some(8.0), &[Doubt::Parts]),
            (|p| p.same_in_serving = true, &[Doubt::PerServing]),
            (|p| p.prepared = true, &[Doubt::Prepared]),
        ];
        for (at, (change, doubts)) in cases.into_iter().enumerate() {
            assert_eq!(with(change).doubts, doubts, "case {at}");
        }
        assert_eq!(with(|p| p.per_100.fat = Some(300.0)).per_100.fat, None);
        assert_eq!(with(|p| p.per_100.carbs = Some(99.0)).per_100.fat, None);
        assert_eq!(
            with(|p| p.per_100.kcal = Some(276.0)).per_100.kcal,
            Some(66.0)
        );
        // Sweet wine, and energy that was typed in both ways.
        let wine = with(|p| (p.unit, p.per_100.kcal) = (Unit::Ml, Some(276.0)));
        assert_eq!(
            (wine.doubts, wine.per_100.kcal),
            (vec![Doubt::Energy], Some(276.0))
        );
        let both = with(|p| (p.kj, p.per_100.kcal) = (Some(1155.0), Some(276.0)));
        assert_eq!(both.doubts, [Doubt::Energy]);
        let empty = with(|p| {
            let zero = Some(0.0);
            (p.per_100.kcal, p.per_100.fat) = (zero, zero);
            (p.per_100.protein, p.per_100.carbs) = (zero, zero);
        });
        assert_eq!(empty.doubts, [Doubt::Empty]);
    }

    #[test]
    fn names_and_sizes_make_sense() {
        let title = |name: &str, brand: &str| {
            let product = with(|p| (p.name, p.brand) = (name.to_owned(), brand.to_owned()));
            product.title(&code())
        };
        assert_eq!(title("Coca-Cola Zero", "Coca Cola"), "Coca-Cola Zero");
        assert_eq!(title("", "Luční"), "Luční");
        assert_eq!(title(" ", ""), "Výrobek 4006381333931");
        assert_eq!(title(&"ř".repeat(200), "Luční").chars().count(), 100);
        let sizes = |serving, package| {
            let product = with(|p| (p.serving, p.package) = (Some(serving), Some(package)));
            (product.serving, product.package)
        };
        assert_eq!(sizes(30.0, 150.0), (Some(30.0), Some(150.0)));
        assert_eq!(sizes(300.0, 150.0), (None, Some(150.0)));
        assert_eq!(sizes(0.0, 100_000.0), (None, None));
    }
}
