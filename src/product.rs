//! A product as its package describes it, and what of that can be believed.
//! Other people typed the values in, so they may be wrong or missing.

use serde::{Deserialize, Serialize};

use crate::barcode::Barcode;
use crate::details::{Details, ROUNDING};
use crate::evident;
use crate::nutrition::{Flags, Item, MAX_GRAMS, MAX_NAME_CHARS, Origin, RawValues, Unit, tenths};
use crate::text::{tidy, tidy_within};

/// In 100 of the unit; `None` is not zero but unknown.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Nutrients {
    pub kcal: Option<f64>,
    pub protein: Option<f64>,
    pub carbs: Option<f64>,
    pub fat: Option<f64>,
    /// How much it may be when the fat is doubted, else the same.
    pub fat_high: Option<f64>,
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
    /// It is in kJ, or some fat is missing.
    UnclearEnergy,
    /// Its kJ and its kcal are not the same energy.
    TwoEnergies,
    /// More than the nutrients have.
    MoreEnergy,
    /// Less than that.
    Energy,
    SaturatedFat,
    Parts,
    PerServing,
    Prepared,
    Empty,
    #[serde(rename = "not_per_100")]
    NotPer100,
    Approximate,
    FatFell,
}

/// The same for a drink that may be an alcoholic one.
const MORE_ENERGY_OR_ALCOHOL: &str = "Kalorií je víc, než dají uvedené živiny. U alkoholu je to v pořádku, jinak může být víc tuku: porovnej čísla s obalem.";

/// A doubt with a Czech sentence: what is wrong and what to do about it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct DoubtSaid {
    code: Doubt,
    message: &'static str,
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

/// Food with energy that its label does not explain, and it is not fat.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    /// With at most so many grams of alcohol in 100 ml.
    AlcoholicDrink(u8),
    /// Its acid is no nutrient of a label.
    Vinegar,
    /// They have a lot of fibre, which many labels leave out.
    Legumes,
}

/// A product as it was typed in, before anybody looked at it.
#[derive(Debug, Clone, Default)]
pub struct Declared {
    pub name: String,
    pub brand: String,
    pub quantity: String,
    pub unit: Unit,
    pub per_100: Nutrients,
    /// Counts without kcal or when it is more, else it can only confirm them.
    pub kj: Option<f64>,
    /// It was only computed from the nutrients, so it confirms nothing.
    pub is_kj_computed: bool,
    pub serving: Option<f64>,
    pub package: Option<f64>,
    /// The size of a serving that has the same values as 100.
    pub same_in_serving: Option<f64>,
    /// Which 100 the values are of is not said, or it is something else.
    pub not_per_100: bool,
    /// Zeros were read from the package, nobody left them there unfilled.
    pub are_zeros_true: bool,
    /// The fat is only "about" this.
    pub about_fat: bool,
    /// So is another value.
    pub about_others: bool,
    /// Grams in 100: it has energy and is no nutrient of a label.
    pub alcohol: Option<f64>,
    /// Sweeteners that count as carbohydrates, with less energy.
    pub polyols: Option<f64>,
    pub group: Option<Group>,
    /// Is it known what kind of food it is?
    pub is_category_known: bool,
    /// `None` unless its kind settles them.
    pub flags: Option<Flags>,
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
    /// `None` unless its kind settles them, see `settled_flags`.
    #[serde(default)]
    flags: Option<Flags>,
    /// Had its name a say in `flags`, next to the categories, which are not
    /// kept? Not in what older versions have kept.
    #[serde(default)]
    is_name_judged: bool,
    #[serde(default)]
    is_category_known: bool,
    /// The last fat that could be believed, while this one is not.
    #[serde(default)]
    fat_before: Option<f64>,
}

const KJ_IN_KCAL: f64 = 4.184;
/// Kcal in a gram.
const FAT_KCAL: f64 = 9.0;
const ALCOHOL_KCAL: f64 = 7.0;
/// Drinks with alcohol have hardly any protein, beer the most, and no fat.
const PROTEIN_WITH_ALCOHOL: f64 = 1.0;
const FAT_WITH_ALCOHOL: f64 = 0.5;
/// From erythritol to the others.
const POLYOLS_KCAL: (f64, f64) = (0.0, 2.4);
/// Pure fat has 900 kcal.
const MAX_KCAL: f64 = 950.0;
/// What is in 100 may weigh a little more by rounding, or in a syrup.
const MAX_WEIGHT: f64 = 105.0;
/// What nutrients may not explain besides rounding, in kcal: acids of sour
/// food, and labels that take means of many batches.
const ACIDS_KCAL: f64 = 3.0;
const VINEGAR_KCAL: f64 = 35.0;
const MEANS: f64 = 0.02;
/// How far apart kJ and kcal of one label may be, in kcal: by rounding, and
/// because a gram of fat has 37 kJ or 9 kcal, one of sugar 17 kJ or 4 kcal.
const APART: (f64, f64) = (1.0, 0.03);
/// Fibre that nobody wrote down, of the carbohydrates and at most in grams.
const SILENT_FIBER: (f64, f64) = (0.15, 8.0);
const SILENT_FIBER_OF_LEGUMES: (f64, f64) = (0.6, 20.0);

impl Doubt {
    fn message(self) -> &'static str {
        match self {
            Self::Impossible => "Některé číslo nebylo možné, proto tu chybí. Doplň ho podle obalu.",
            Self::KjAsKcal => {
                "Energie byla nejspíš napsaná v kJ, proto je přepočítaná na kcal. Porovnej ji s obalem."
            }
            Self::UnclearEnergy => {
                "Energie nejspíš není správně, nebo chybí tuk. Co tu není, doplň podle obalu."
            }
            Self::TwoEnergies => {
                "Energie v kJ a v kcal je každá jiná, počítá se s tou vyšší. Porovnej obě s obalem."
            }
            Self::MoreEnergy => {
                "Čísla k sobě nesedí: kalorií je víc, než dají uvedené živiny, tuku tedy může být víc. Porovnej je s obalem."
            }
            Self::Energy => {
                "Čísla k sobě nesedí: podle živin by to mělo mít víc kalorií. Porovnej je s obalem, v pořádku je to jen u sladidel."
            }
            Self::SaturatedFat => {
                "Nasycených tuků je víc než všech tuků, a to nejde, proto tu tuk chybí. Doplň ho podle obalu."
            }
            Self::Parts => "Cukrů je víc než všech sacharidů, a to nejde. Porovnej čísla s obalem.",
            Self::PerServing => {
                "Porce má stejná čísla jako 100 g, jedno z toho je špatně. Podívej se na obal, kolik je ve 100 g."
            }
            Self::Prepared => {
                "Čísla platí pro hotové jídlo, ne pro to, co je v obalu. Jako množství zadej, kolik hotového jídla to je."
            }
            Self::Empty => {
                "Všechna čísla byla nulová, nejspíš je nikdo nevyplnil, proto tu chybí. Doplň je podle obalu."
            }
            Self::NotPer100 => {
                "Čísla nejspíš neplatí pro 100 g ani 100 ml, proto tu chybí. Doplň je podle obalu."
            }
            Self::Approximate => "Některé číslo je jen přibližné. Přesné najdeš na obalu.",
            Self::FatFell => {
                "Dřív tu bylo tuku víc, možná ho někdo opsal špatně. Porovnej tuk s obalem."
            }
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

/// How much more than the number on a label there may be, by the usual way of
/// rounding: to a tenth, from ten to a gram, and up to half a gram is nothing.
fn rounded_off(grams: f64) -> f64 {
    let whole = grams.fract() == 0.0;
    if grams == 0.0 || (grams >= 10.0 && whole) {
        0.5
    } else {
        0.05
    }
}

/// How much more fat than it says a label may have by the rules of the EU.
fn tolerated(fat: f64) -> f64 {
    match fat {
        ..10.0 => 1.5,
        10.0..40.0 => fat * 0.2,
        _ => 8.0,
    }
}

/// Is the second fat so much lower that one of them may be a mistake?
fn has_fallen(before: f64, now: f64) -> bool {
    before - now > f64::max(0.5, before * 0.2)
}

impl Nutrients {
    /// Those that are only shown.
    fn details(&self) -> Details {
        Details {
            saturated_fat: self.saturated_fat.into(),
            sugars: self.sugars.into(),
            salt: self.salt.into(),
        }
    }

    /// The least and the most energy that the nutrients have, when all are
    /// known.
    fn energy(&self, polyols: Option<f64>) -> Option<(f64, f64)> {
        let carbs = self.carbs?;
        let polyols = polyols.unwrap_or(0.0);
        // Some leave them out of the carbohydrates.
        let sugars = if polyols > carbs + ROUNDING {
            carbs
        } else {
            (carbs - polyols).max(0.0)
        };
        let certain =
            (self.protein? + sugars) * 4.0 + self.fat? * FAT_KCAL + self.fiber.unwrap_or(0.0) * 2.0;
        let (least, most) = POLYOLS_KCAL;
        Some((certain + polyols * least, certain + polyols * most))
    }

    /// Protein, carbohydrates and fat together.
    fn weight(&self) -> f64 {
        [self.protein, self.carbs, self.fat]
            .into_iter()
            .flatten()
            .sum()
    }

    /// Energy of fibre that the label does not tell.
    fn silent_fiber(&self, declared: &Declared) -> Option<f64> {
        let (share, most) = match declared.group {
            Some(Group::Legumes) => SILENT_FIBER_OF_LEGUMES,
            _ => SILENT_FIBER,
        };
        let grams = (self.carbs? * share).min(most);
        Some(if self.fiber.is_some() {
            0.0
        } else {
            grams * 2.0
        })
    }

    /// Energy of what is no nutrient of a label, in food of this group.
    fn untold(&self, declared: &Declared) -> f64 {
        match declared.group {
            Some(Group::AlcoholicDrink(most)) => {
                // A third of what is left is water also in the strongest one.
                let room = (100.0 - self.weight()).max(0.0) * 0.65;
                let most = f64::from(most).min(room);
                let told = declared.alcohol.unwrap_or(0.0);
                ACIDS_KCAL + (most - told).max(0.0) * ALCOHOL_KCAL
            }
            Some(Group::Vinegar) => VINEGAR_KCAL,
            Some(Group::Legumes) | None => ACIDS_KCAL,
        }
    }

    /// The energy that not even rounding explains, nor what labels do not
    /// tell. Fat has the most of it in a gram and little is written easily,
    /// so it may be that.
    fn unexplained(&self, declared: &Declared) -> Option<f64> {
        let off = (rounded_off(self.protein?) + rounded_off(self.carbs?)) * 4.0
            + rounded_off(self.fat?) * FAT_KCAL
            + self.fiber.map_or(0.0, rounded_off) * 2.0;
        let kcal = self.kcal?;
        let alcohol = declared.alcohol.unwrap_or(0.0) * ALCOHOL_KCAL;
        let (_, energy) = self.energy(declared.polyols)?;
        let more = kcal - energy - alcohol;
        (more > off + self.silent_fiber(declared)? + self.untold(declared) + kcal * MEANS)
            .then_some(more)
    }

    /// Was nothing filled in but zeros?
    fn is_empty(&self) -> bool {
        let needed = [self.kcal, self.protein, self.carbs, self.fat];
        let more = [self.fiber, self.saturated_fat, self.sugars, self.salt];
        needed.iter().all(|value| *value == Some(0.0))
            && more.iter().flatten().all(|value| *value == 0.0)
    }

    /// There may be so much fat, if that is possible.
    fn suspect_fat(&mut self, grams: f64) {
        let others = [self.protein, self.carbs]
            .into_iter()
            .flatten()
            .sum::<f64>();
        let most = (100.0 - others).max(0.0);
        self.fat_high = self.fat_high.map(|high| high.max(grams.min(most)));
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
        if self.weight() > MAX_WEIGHT {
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
            fat_high: tenth(self.fat_high),
            fiber: tenth(self.fiber),
            saturated_fat: tenth(self.saturated_fat),
            sugars: tenth(self.sugars),
            salt: self.salt.map(|salt| (salt * 100.0).round() / 100.0),
        }
    }
}

/// What the number typed in as kcal is.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Energy {
    Kcal,
    /// It is in kJ: so much in kcal.
    Kj(f64),
    /// In kJ, or right and some fat is missing. Nobody can tell which.
    Either,
}

fn energy(declared: &Declared) -> Energy {
    let per_100 = &declared.per_100;
    let known = per_100.kcal.zip(per_100.energy(declared.polyols));
    let Some(((kcal, (least, most)), fiber)) = known.zip(per_100.silent_fiber(declared)) else {
        return Energy::Kcal;
    };
    let converted = kcal / KJ_IN_KCAL;
    let alcohol = declared.alcohol.unwrap_or(0.0) * ALCOHOL_KCAL;
    let untold = match declared.group {
        Some(Group::AlcoholicDrink(_) | Group::Vinegar) => per_100.untold(declared),
        Some(Group::Legumes) | None => 0.0,
    };
    let most = most + alcohol + untold + fiber;
    // Labels round, and little energy by more of it.
    let below = f64::max(least * 0.2, f64::min(least * 0.5, 3.0));
    let above = f64::max(most * 0.2, f64::min(most * 0.5, 10.0));
    if converted < least - below || converted > most + above {
        return Energy::Kcal;
    }
    let is_about = |a: f64, b: f64| (a - b).abs() <= b * 0.05;
    let typed_kj = declared.kj.filter(|_| !declared.is_kj_computed);
    // Both numbers are there, only in the wrong places.
    if converted > 1.0 && typed_kj.is_some_and(|kj| is_about(kj, converted)) {
        return Energy::Kj(converted);
    }
    let Some(more) = per_100.unexplained(declared) else {
        return Energy::Kcal;
    };
    if typed_kj.is_some_and(|kj| is_about(kj, kcal)) {
        return Energy::Kj(converted);
    }
    let in_kj = kcal * KJ_IN_KCAL;
    // Exactly the same was computed from it by somebody.
    if typed_kj.is_some_and(|kj| is_about(kj, in_kj) && (kj - in_kj).abs() > 0.6) {
        return Energy::Kcal;
    }
    // Could it be fat, or has beer none?
    let is_drink = matches!(declared.group, Some(Group::AlcoholicDrink(_)));
    if is_drink || per_100.weight() + more / FAT_KCAL > 100.0 {
        return Energy::Kj(converted);
    }
    Energy::Either
}

/// The higher energy when somebody wrote both and they contradict each other:
/// it is safer to count with, and tells of fat that is missing.
fn higher_of_two(kcal: f64, declared: &Declared) -> Option<f64> {
    let typed_kj = declared.kj.filter(|_| !declared.is_kj_computed)?;
    let other = typed_kj / KJ_IN_KCAL;
    let higher = kcal.max(other);
    let (rounding, share) = APART;
    let is_same = (kcal - other).abs() <= rounding + higher * share;
    // What no food can have is not counted with.
    let possible = Some(higher)
        .filter(|kcal| *kcal <= MAX_KCAL)
        .unwrap_or(kcal);
    (!is_same).then_some(possible)
}

fn is_over(part: Option<f64>, whole: Option<f64>) -> bool {
    part.zip(whole)
        .is_some_and(|(part, whole)| part > whole + ROUNDING)
}

/// Raises `fat_high` to what the fat may be, and says why.
fn doubted_fat(per_100: &mut Nutrients, declared: &Declared) -> Vec<Doubt> {
    let mut doubts = Vec::new();
    if let Some((more, fat)) = per_100.unexplained(declared).zip(per_100.fat) {
        per_100.suspect_fat(fat + more / FAT_KCAL);
        doubts.push(Doubt::MoreEnergy);
    }
    if declared.about_fat || declared.about_others {
        if let Some(fat) = per_100.fat.filter(|_| declared.about_fat) {
            per_100.suspect_fat(fat + tolerated(fat));
        }
        doubts.push(Doubt::Approximate);
    }
    if let Some(serving) = declared.same_in_serving {
        let all = per_100.weight();
        // They cannot be of the serving when 100 would weigh more than that.
        if let Some(fat) = per_100.fat.filter(|_| all <= serving) {
            per_100.suspect_fat(fat * 100.0 / serving);
        }
        doubts.push(Doubt::PerServing);
    }
    if declared.prepared {
        doubts.push(Doubt::Prepared);
    }
    doubts
}

/// How a name says that the food is as it is eaten, not as it is sold.
const PREPARED: &str = "po přípravě";

/// Does the name of a food say that it is prepared? As its last word: a
/// "hotová směs" is still a powder.
pub fn is_called_prepared(name: &str) -> bool {
    let words = [
        "přípravě",
        "připravená",
        "připravené",
        "připravený",
        "hotová",
        "hotové",
        "hotový",
        "prepared",
    ];
    name.split([',', '(', ')']).any(|part| {
        let last = part.split_whitespace().last().unwrap_or_default();
        words.contains(&last.to_lowercase().as_str())
    })
}

/// A text of a package, if it says anything.
fn text(text: &str) -> Option<String> {
    Some(tidy_within(text, MAX_NAME_CHARS)).filter(|text| !text.is_empty())
}

/// Of what is not nutrients only what fits in with them: else it would explain
/// energy that is of fat.
fn without_nonsense(mut declared: Declared) -> Declared {
    let weight = declared.per_100.weight();
    let carbs = declared.per_100.carbs.unwrap_or(0.0);
    let fits = |more: f64| more >= 0.0 && weight + more <= MAX_WEIGHT;
    // Polyols are carbohydrates.
    let is_in = |polyols: f64| (0.0..=carbs + ROUNDING).contains(&polyols);
    declared.polyols = (declared.polyols).filter(|polyols| is_in(*polyols) || fits(*polyols));
    declared.alcohol = declared.alcohol.filter(|alcohol| fits(*alcohol));
    declared
}

impl Product {
    /// Keeps what can be true and says what may not be.
    pub fn new(declared: Declared) -> Self {
        let declared = without_nonsense(declared);
        let mut doubts = Vec::new();
        let mut per_100 = declared.per_100;
        per_100.kcal = per_100.kcal.or(declared.kj.map(|kj| kj / KJ_IN_KCAL));
        if declared.not_per_100 {
            per_100 = Nutrients::default();
            doubts.push(Doubt::NotPer100);
        }
        if per_100.is_empty() && !declared.are_zeros_true {
            per_100 = Nutrients::default();
            doubts.push(Doubt::Empty);
        }
        if let Some(kcal) = per_100.kcal {
            match energy(&declared) {
                Energy::Kcal => {
                    if let Some(higher) = higher_of_two(kcal, &declared) {
                        per_100.kcal = Some(higher);
                        doubts.push(Doubt::TwoEnergies);
                    }
                }
                Energy::Kj(kcal) => {
                    per_100.kcal = Some(kcal);
                    doubts.push(Doubt::KjAsKcal);
                }
                Energy::Either => {
                    per_100.kcal = None;
                    // Nobody typed in the fat, or there is none.
                    per_100.fat = per_100.fat.filter(|fat| *fat > 0.0);
                    doubts.push(Doubt::UnclearEnergy);
                }
            }
        }
        if per_100.drop_impossible() {
            doubts.push(Doubt::Impossible);
        }
        if is_over(per_100.saturated_fat, per_100.fat) {
            per_100.fat = None;
            doubts.push(Doubt::SaturatedFat);
        }
        per_100.fat_high = per_100.fat;
        doubts.extend(doubted_fat(&mut per_100, &declared));
        if let Some((kcal, (energy, _))) = per_100.kcal.zip(per_100.energy(declared.polyols))
            && energy - kcal > f64::max(30.0, energy * 0.2)
        {
            doubts.push(Doubt::Energy);
        }
        if is_over(per_100.sugars, per_100.carbs) {
            doubts.push(Doubt::Parts);
        }
        let size = |size: Option<f64>| size.filter(|size| (1.0..=MAX_GRAMS).contains(size));
        let package = size(declared.package);
        let serving = size(declared.serving);
        let (serving, package) = if declared.prepared {
            // The amount is of the prepared food. The package weighs what is
            // sold, and so may a serving that is no larger, unless it is a
            // volume of something that is weighed.
            let is_sold = |serving: &f64| {
                package.map_or(declared.unit == Unit::G, |package| *serving <= package)
            };
            (serving.filter(|serving| !is_sold(serving)), None)
        } else {
            let fits = |serving: &f64| package.is_none_or(|package| *serving <= package);
            (serving.filter(fits), package)
        };
        Self {
            name: tidy(&declared.name),
            brand: text(declared.brand.split(',').next().unwrap_or_default()),
            quantity: text(&declared.quantity),
            unit: declared.unit,
            per_100: per_100.rounded(),
            serving: serving.map(tenths),
            package: package.map(tenths),
            doubts,
            flags: declared.flags,
            is_name_judged: true,
            is_category_known: declared.is_category_known,
            fat_before: None,
        }
    }

    /// The same product after it was asked for again. When its fat is much
    /// lower than the last one that could be believed, either may be the
    /// mistake, until it is the same the next time. So no mistake stays for
    /// good, whichever of them it was.
    pub fn after(mut self, old: &Self) -> Self {
        if self.is_prepared() != old.is_prepared() {
            // Water was added, or is no more.
            return self;
        }
        let before = if old.is_believable() {
            old.per_100.fat
        } else {
            old.fat_before
        };
        let Some((fat, before)) = self.per_100.fat.zip(before) else {
            self.fat_before = before;
            return self;
        };
        let is_confirmed = old.is_to_confirm()
            && (old.per_100.fat).is_some_and(|old| !has_fallen(old, fat) && !has_fallen(fat, old));
        if is_confirmed {
            return self;
        }
        if has_fallen(before, fat) {
            self.per_100.suspect_fat(before);
            self.doubts.push(Doubt::FatFell);
        }
        if !self.is_believable() {
            self.fat_before = Some(before);
        }
        self
    }

    /// Will the next answer tell whether the fat is right?
    pub fn is_to_confirm(&self) -> bool {
        self.doubts.contains(&Doubt::FatFell)
    }

    /// Is all there and does it fit together?
    pub fn is_believable(&self) -> bool {
        let is_fine = |doubt: &Doubt| *doubt == Doubt::Prepared;
        self.missing().is_empty() && self.doubts.iter().all(is_fine)
    }

    /// The flags that its kind settles, `None` when nobody knows them. A kind is
    /// told also by the fat, so with values in doubt it may be something else.
    /// Too little energy makes no plain yogurt fried, though.
    pub fn settled_flags(&self) -> Option<&Flags> {
        let is_light = |doubt: &Doubt| [Doubt::Energy, Doubt::Prepared].contains(doubt);
        let is_light = || self.doubts.iter().all(is_light);
        let brand = self.brand.as_deref().unwrap_or_default();
        let is_dairy = || evident::is_dairy(&self.name, brand);
        self.flags
            .as_ref()
            .filter(|_| self.is_believable() || is_light() && is_dairy())
    }

    /// Would its name tell its flags, but an older version kept it without a
    /// word why there are none? Only a new answer can say what is against it.
    pub fn is_to_judge(&self) -> bool {
        let brand = self.brand.as_deref().unwrap_or_default();
        self.flags.is_none() && !self.is_name_judged && !evident::is_open(&self.name, brand)
    }

    /// May it have flags that no other name of it tells? Its name as it was
    /// written counts, not with the brand that `name` adds. Also when nobody
    /// knows its flags or they are not those of the name: what speaks against
    /// the name is not kept.
    pub fn is_open(&self) -> bool {
        let brand = self.brand.as_deref().unwrap_or_default();
        !evident::are_told(self.flags.as_ref(), &self.name, brand)
    }

    /// Are the values and amounts of the food as it is eaten, not as sold?
    pub fn is_prepared(&self) -> bool {
        self.doubts.contains(&Doubt::Prepared)
    }

    pub fn doubts_said(&self) -> Vec<DoubtSaid> {
        // What a yogurt drink has, no drink with alcohol does. A cream liqueur
        // is not told from it, but there the fat matters anyway.
        let has_at_most = |value: Option<f64>, most: f64| value.is_some_and(|had| had <= most);
        let may_be_alcoholic = self.unit == Unit::Ml
            && !self.is_category_known
            && has_at_most(self.per_100.protein, PROTEIN_WITH_ALCOHOL)
            && has_at_most(self.per_100.fat, FAT_WITH_ALCOHOL);
        let doubts = self.doubts.iter().map(|doubt| DoubtSaid {
            code: *doubt,
            message: match doubt {
                Doubt::MoreEnergy if may_be_alcoholic => MORE_ENERGY_OR_ALCOHOL,
                doubt => doubt.message(),
            },
        });
        doubts.collect()
    }

    /// The name with the brand, unless that is in it: two yogurts of the same
    /// name are not the same food. It also says when the food is prepared, so
    /// that everybody knows what the amount is of.
    /// `None` when it has neither.
    pub fn name(&self) -> Option<String> {
        let plain = |text: &str| -> String {
            let letters = text.chars().filter(|letter| letter.is_alphanumeric());
            letters.flat_map(char::to_lowercase).collect()
        };
        let title = match &self.brand {
            None if self.name.is_empty() => return None,
            Some(brand) if self.name.is_empty() => brand.clone(),
            Some(brand) if !plain(&self.name).contains(&plain(brand)) => {
                format!("{}, {brand}", self.name)
            }
            _ => self.name.clone(),
        };
        if !self.is_prepared() || is_called_prepared(&title) {
            return Some(tidy_within(&title, MAX_NAME_CHARS));
        }
        let room = MAX_NAME_CHARS - PREPARED.chars().count() - 2;
        Some(format!("{}, {PREPARED}", tidy_within(&title, room)))
    }

    /// Something to call it always.
    pub fn title(&self, code: &Barcode) -> String {
        self.name().unwrap_or_else(|| format!("Výrobek {code}"))
    }

    /// Is any of the needed values known?
    pub fn has_values(&self) -> bool {
        let values = &self.per_100;
        let needed = [values.kcal, values.protein, values.carbs, values.fat];
        needed.iter().any(Option::is_some)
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
            fat_high: values.fat_high.map(part),
            fiber: part(values.fiber.unwrap_or(0.0)),
            details: values.details().times(amount / 100.0).into(),
        };
        // The doubts tell of those that cannot be.
        let values = values.with_possible_details(amount);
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
    use crate::dice::Dice;

    const ZEROS: Nutrients = Nutrients {
        kcal: Some(0.0),
        protein: Some(0.0),
        carbs: Some(0.0),
        fat: Some(0.0),
        fat_high: None,
        fiber: None,
        saturated_fat: None,
        sugars: None,
        salt: None,
    };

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
        // A drink with a sweetener: its salt says that somebody filled it in.
        let zeros = |salt: Option<f64>| {
            with(|drink| {
                drink.unit = Unit::Ml;
                drink.per_100 = Nutrients { salt, ..ZEROS };
            })
        };
        let drink = zeros(Some(0.02));
        assert_eq!((&drink.doubts, drink.missing()), (&vec![], vec![]));
        for empty in [zeros(None), zeros(Some(0.0))] {
            assert_eq!(
                (&empty.doubts, empty.missing().len()),
                (&vec![Doubt::Empty], 4)
            );
        }
    }

    #[test]
    fn alcohol_is_mentioned_only_for_an_unknown_drink() {
        let of = |unit: Unit, is_category_known: bool, protein: f64, fat: f64| {
            let product = with(|product| {
                product.per_100.kcal = Some(70.0);
                (product.per_100.protein, product.per_100.fat) = (Some(protein), Some(fat));
                (product.unit, product.is_category_known) = (unit, is_category_known);
            });
            product.doubts_said()[0].message
        };
        let message = |unit, is_category_known| of(unit, is_category_known, 0.5, 0.0);
        let (short, long) = (message(Unit::G, false), message(Unit::Ml, false));
        assert!(short.contains("tuku tedy může být víc.") && !short.contains("alkohol"));
        assert!(long.contains("víc tuku"));
        assert!(long.contains("alkohol"));
        assert_eq!(
            [message(Unit::G, true), message(Unit::Ml, true)],
            [short; 2]
        );
        // A yogurt drink is none.
        assert_eq!(of(Unit::Ml, false, 3.1, 0.0), short);
        assert_eq!(of(Unit::Ml, false, 0.5, 1.5), short);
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
        let cases: [(Change, &[Doubt]); 15] = [
            (|p| p.per_100.fat = Some(300.0), &[Doubt::Impossible]),
            (|p| p.per_100.fat = Some(-1.0), &[Doubt::Impossible]),
            (|p| p.per_100.fat = Some(f64::NAN), &[Doubt::Impossible]),
            (|p| p.per_100.carbs = Some(99.0), &[Doubt::Impossible]),
            (|p| p.per_100.kcal = Some(276.0), &[Doubt::UnclearEnergy]),
            (
                |p| (p.kj, p.per_100.kcal) = (Some(276.0), Some(276.0)),
                &[Doubt::KjAsKcal],
            ),
            (|p| p.per_100.kcal = Some(160.0), &[Doubt::MoreEnergy]),
            (|p| p.per_100.kcal = Some(30.0), &[Doubt::Energy]),
            (
                |p| p.per_100.saturated_fat = Some(5.0),
                &[Doubt::SaturatedFat],
            ),
            (|p| p.per_100.sugars = Some(8.0), &[Doubt::Parts]),
            (|p| p.same_in_serving = Some(30.0), &[Doubt::PerServing]),
            (|p| p.prepared = true, &[Doubt::Prepared]),
            (|p| p.not_per_100 = true, &[Doubt::NotPer100]),
            (|p| p.about_fat = true, &[Doubt::Approximate]),
            (|p| p.about_others = true, &[Doubt::Approximate]),
        ];
        for (at, (change, doubts)) in cases.into_iter().enumerate() {
            assert_eq!(with(change).doubts, doubts, "case {at}");
        }
        // Energy that was typed in both ways is no mistake of the unit.
        let both = with(|p| (p.kj, p.per_100.kcal) = (Some(1160.0), Some(276.0)));
        assert_eq!(both.doubts, [Doubt::MoreEnergy]);
        // Port wine, and cream in millilitres with kJ.
        let drink = |values: [f64; 4], alcohol: Option<f64>| {
            with(|p| {
                let [kcal, protein, carbs, fat] = values.map(Some);
                (p.unit, p.alcohol) = (Unit::Ml, alcohol);
                p.per_100 = Nutrients {
                    kcal,
                    protein,
                    carbs,
                    fat,
                    ..Nutrients::default()
                };
            })
        };
        assert_eq!(drink([160.0, 0.1, 12.0, 0.0], Some(15.8)).doubts, []);
        assert_eq!(
            drink([862.0, 2.5, 4.0, 20.0], None).doubts,
            [Doubt::UnclearEnergy]
        );
    }

    #[test]
    fn doubted_fat_is_unknown_or_has_an_upper_estimate() {
        let fat = |change: fn(&mut Declared)| {
            let per_100 = with(change).per_100;
            (per_100.fat, per_100.fat_high)
        };
        type Change = fn(&mut Declared);
        let cases: [(Change, Option<f64>, Option<f64>); 15] = [
            (|_| {}, Some(3.0), Some(3.0)),
            (|p| p.per_100.fat = Some(300.0), None, None),
            (|p| p.per_100.carbs = Some(99.0), None, None),
            (|p| p.per_100.saturated_fat = Some(4.0), None, None),
            (
                |p| p.per_100.saturated_fat = Some(3.4),
                Some(3.0),
                Some(3.0),
            ),
            (|p| p.per_100 = ZEROS, None, None),
            (|p| p.not_per_100 = true, None, None),
            // The energy of the yogurt is of 3 g.
            (|p| p.per_100.fat = Some(0.0), Some(0.0), Some(3.2)),
            (|p| p.per_100.fat = Some(1.0), Some(1.0), Some(3.2)),
            (|p| p.same_in_serving = Some(30.0), Some(3.0), Some(10.0)),
            // A larger serving, and one that would weigh less than its parts.
            (|p| p.same_in_serving = Some(300.0), Some(3.0), Some(3.0)),
            (|p| p.same_in_serving = Some(12.0), Some(3.0), Some(3.0)),
            // True for what the amount is of.
            (|p| p.prepared = true, Some(3.0), Some(3.0)),
            (|p| p.about_fat = true, Some(3.0), Some(4.5)),
            (|p| p.about_others = true, Some(3.0), Some(3.0)),
        ];
        for (at, (change, likely, high)) in cases.into_iter().enumerate() {
            assert_eq!(fat(change), (likely, high), "case {at}");
        }
        // Never more than fits, and it gets to the item.
        let bun = with(|p| (p.per_100.kcal, p.per_100.fat) = (Some(900.0), Some(0.0)));
        assert_eq!(bun.per_100.fat_high, Some(90.7));
        let item = with(|p| p.per_100.fat = Some(0.0)).item(&code(), 500.0);
        let values = item.expect("an item").values;
        assert_eq!((values.fat, values.fat_high), (0.0, 16.0));
    }

    #[test]
    fn energy_that_is_no_fat_is_no_doubt() {
        let label = |values: [f64; 4], group: Option<Group>, polyols: Option<f64>| {
            let product = with(|p| {
                let [kcal, protein, carbs, fat] = values.map(Some);
                (p.group, p.polyols) = (group, polyols);
                p.per_100 = Nutrients {
                    kcal,
                    protein,
                    carbs,
                    fat,
                    ..Nutrients::default()
                };
            });
            (product.per_100.fat_high, product.doubts)
        };
        let drink = Some(Group::AlcoholicDrink(63));
        let fine = |fat: f64| (Some(fat), vec![]);
        // Beer, wine, spirits, egg liqueur.
        assert_eq!(label([43.0, 0.5, 3.6, 0.0], drink, None), fine(0.0));
        assert_eq!(label([83.0, 0.1, 2.6, 0.0], drink, None), fine(0.0));
        assert_eq!(label([231.0, 0.0, 0.0, 0.0], drink, None), fine(0.0));
        assert_eq!(label([285.0, 4.0, 28.0, 6.0], drink, None), fine(6.0));
        // Nobody said that it is beer.
        let unknown = label([43.0, 0.5, 3.6, 0.0], None, None);
        assert_eq!(unknown, (Some(3.0), vec![Doubt::MoreEnergy]));
        let liqueur = with(|p| {
            (p.group, p.per_100.kcal) = (drink, Some(300.0));
            p.per_100.saturated_fat = Some(8.0);
        });
        assert_eq!(
            (liqueur.per_100.fat, liqueur.doubts),
            (None, vec![Doubt::SaturatedFat])
        );
        // Acid, and fibre that is not told.
        let vinegar = [21.0, 0.0, 0.6, 0.0];
        assert_eq!(label(vinegar, Some(Group::Vinegar), None), fine(0.0));
        assert_eq!(label(vinegar, None, None).1, [Doubt::MoreEnergy]);
        let beans = [96.0, 6.5, 13.0, 0.6];
        assert_eq!(label(beans, Some(Group::Legumes), None), fine(0.6));
        assert_eq!(label(beans, None, None).1, [Doubt::MoreEnergy]);
        // Hummus without its fat, and a chocolate that somebody calls a drink.
        let hummus = label([270.0, 7.0, 11.0, 0.0], Some(Group::Legumes), None);
        assert_eq!(hummus, (None, vec![Doubt::UnclearEnergy]));
        let chocolate = label([546.0, 7.0, 50.0, 0.0], drink, None);
        assert_eq!(chocolate, (Some(35.3), vec![Doubt::MoreEnergy]));
        // As fat it would not fit in, so it is sugar with kJ.
        let sugar = label([1700.0, 0.0, 100.0, 0.0], None, None);
        assert_eq!(sugar, (Some(0.0), vec![Doubt::KjAsKcal]));
        // Chewing gum, sweets of erythritol, polyols beside the carbohydrates.
        assert_eq!(label([155.0, 0.0, 65.0, 0.0], None, Some(64.0)), fine(0.0));
        assert_eq!(label([10.0, 0.0, 98.0, 0.0], None, Some(96.0)), fine(0.0));
        assert_eq!(label([155.0, 0.0, 1.0, 0.0], None, Some(64.0)), fine(0.0));
        // They do not hide the fat of a chocolate.
        let chocolate = label([450.0, 6.0, 50.0, 25.0], None, Some(40.0));
        assert_eq!(chocolate, (Some(32.2), vec![Doubt::MoreEnergy]));
    }

    #[test]
    fn kj_typed_in_as_kcal_become_no_fat() {
        let label = |kcal: f64, [protein, carbs, fat]: [f64; 3], kj: Option<f64>, group| {
            let product = with(|p| {
                (p.kj, p.group) = (kj, group);
                p.per_100 = Nutrients {
                    kcal: Some(kcal),
                    protein: Some(protein),
                    carbs: Some(carbs),
                    fat: Some(fat),
                    ..Nutrients::default()
                };
            });
            let doubt = product.doubts.first().copied();
            assert!(product.doubts.len() < 2, "{:?}", product.doubts);
            let values = product.per_100;
            (values.kcal, values.fat, values.fat_high, doubt)
        };
        let converted = |kcal: f64, fat: f64| {
            let doubt = Some(Doubt::KjAsKcal);
            (Some(kcal), Some(fat), Some(fat), doubt)
        };
        let unclear = |fat: Option<f64>| (None, fat, fat, Some(Doubt::UnclearEnergy));
        let puree = [0.5, 17.0, 0.0];
        let milk = [3.4, 4.8, 1.5];
        // The same number twice, or both in the wrong places.
        for kj in [293.0, 70.0] {
            assert_eq!(label(293.0, puree, Some(kj), None), converted(70.0, 0.0));
        }
        assert_eq!(label(197.0, milk, Some(197.0), None), converted(47.0, 1.5));
        // Without a proof, or with one that was computed from the kcal.
        for kj in [None, Some(1225.9)] {
            assert_eq!(label(293.0, puree, kj, None), unclear(None));
        }
        assert_eq!(label(197.0, milk, None, None), unclear(Some(1.5)));
        assert_eq!(label(80.0, [0.9, 3.0, 0.2], None, None), unclear(Some(0.2)));
        // Ham, quark and cheese: with their fat, or in kJ.
        for (kcal, values) in [
            (390.0, [20.0, 2.0, 0.0]),
            (290.0, [12.0, 4.5, 0.0]),
            (370.0, [25.0, 1.0, 0.0]),
        ] {
            assert_eq!(label(kcal, values, None, None), unclear(None));
        }
        // So much fat would not fit in: jam.
        let jam = label(1000.0, [0.4, 60.0, 0.0], None, None);
        assert_eq!(jam, converted(239.0, 0.0));
        // Beer has not so much alcohol, a liqueur may.
        let beer = Some(Group::AlcoholicDrink(12));
        let drink = Some(Group::AlcoholicDrink(63));
        let values = [0.5, 3.6, 0.0];
        assert_eq!(label(180.0, values, None, beer), converted(43.0, 0.0));
        let fine = (Some(180.0), Some(0.0), Some(0.0), None);
        assert_eq!(label(180.0, values, None, drink), fine);
        assert_eq!(
            label(180.0, values, Some(43.0), drink),
            converted(43.0, 0.0)
        );
        let vodka = label(930.0, [0.0, 0.0, 0.0], Some(930.0), drink);
        assert_eq!(vodka, converted(222.0, 0.0));
    }

    #[test]
    fn two_energies_that_contradict_each_other_are_doubted() {
        let energy = |kcal: f64, kj: f64| {
            let product = with(|p| (p.per_100.kcal, p.kj) = (Some(kcal), Some(kj)));
            let values = product.per_100;
            (values.kcal, values.fat_high, product.doubts)
        };
        let two = Doubt::TwoEnergies;
        // Rounded, and by the factors of either unit.
        for kj in [274.0, 276.0, 269.0, 283.0] {
            assert_eq!(energy(66.0, kj), (Some(66.0), Some(3.0), vec![]), "{kj}");
        }
        // The higher one counts, whichever it is, and may tell of more fat.
        let higher = (Some(66.0), Some(3.0), vec![two]);
        assert_eq!(energy(56.0, 276.0), higher);
        assert_eq!(energy(66.0, 176.0), higher);
        assert_eq!(energy(66.0, 0.0), higher);
        let more = vec![two, Doubt::MoreEnergy];
        assert_eq!(energy(66.0, 502.0), (Some(120.0), Some(9.2), more));
        // Not when no food has so much.
        assert_eq!(energy(66.0, 27600.0), higher);
        // Nothing contradicts what was only computed.
        let computed = with(|p| (p.kj, p.is_kj_computed) = (Some(502.0), true));
        assert_eq!(
            (computed.per_100.kcal, computed.doubts),
            (Some(66.0), vec![])
        );
    }

    #[test]
    fn what_does_not_fit_in_explains_no_energy() {
        // Without its fat: 450 kcal, and the nutrients have 224.
        let doubts = |polyols: Option<f64>, alcohol: Option<f64>| {
            with(|p| {
                (p.polyols, p.alcohol) = (polyols, alcohol);
                p.per_100 = Nutrients {
                    kcal: Some(450.0),
                    protein: Some(6.0),
                    carbs: Some(50.0),
                    fat: Some(0.0),
                    ..Nutrients::default()
                };
            })
            .doubts
        };
        assert_eq!(doubts(None, Some(32.0)), []);
        for (polyols, alcohol) in [
            (Some(95.0), None),
            (Some(1000.0), None),
            (Some(-5.0), None),
            (Some(f64::NAN), None),
            (None, Some(50.0)),
            (None, Some(400.0)),
            (None, Some(f64::NAN)),
        ] {
            assert_eq!(doubts(polyols, alcohol), [Doubt::MoreEnergy]);
        }
    }

    #[test]
    fn labels_in_kj_hardly_ever_get_fat_from_it() {
        let count = KINDS.len() * 2000;
        let (mut converted, mut unclear, mut seldom) = (0, 0, Vec::new());
        for (kind, mut label) in labels(count) {
            let fat = label.per_100.fat;
            label.per_100.kcal = label.per_100.kcal.map(|kcal| (kcal * KJ_IN_KCAL).round());
            let product = Product::new(label);
            converted += usize::from(product.doubts.contains(&Doubt::KjAsKcal));
            unclear += usize::from(product.doubts.contains(&Doubt::UnclearEnergy));
            // A little is raised also on a label with kcal.
            let values = product.per_100;
            let raised = values
                .fat_high
                .zip(fat)
                .map_or(0.0, |(high, fat)| high - fat);
            if raised > 3.0 {
                seldom.push((kind, raised));
            }
        }
        println!("of {count}: converted {converted}, unclear {unclear}, raised {seldom:?}");
        assert!(seldom.len() * 1000 < count, "{seldom:?}");
        assert!(converted + unclear > count * 95 / 100);
    }

    /// Consistent, so nothing else speaks against it.
    fn yogurt_with(fat: f64) -> Product {
        with(|p| (p.per_100.fat, p.per_100.kcal) = (Some(fat), Some(39.0 + fat * 9.0)))
    }

    #[test]
    fn fat_that_fell_is_not_believed_at_once() {
        let seen = |product: &Product| (product.per_100.fat_high, product.doubts.clone());
        let fell = (Some(3.0), vec![Doubt::FatFell]);
        let first = yogurt_with(3.0);
        assert_eq!(seen(&yogurt_with(2.5).after(&first)), (Some(2.5), vec![]));
        assert_eq!(seen(&yogurt_with(4.0).after(&first)), (Some(4.0), vec![]));
        let second = yogurt_with(0.0).after(&first);
        assert_eq!(seen(&second), fell);
        assert!(second.is_to_confirm());
        // As much as the water makes of it is no mistake.
        let mut prepared = yogurt_with(0.0);
        prepared.doubts.push(Doubt::Prepared);
        let after = prepared.clone().after(&first);
        assert_eq!(seen(&after), (Some(0.0), vec![Doubt::Prepared]));
        // The next time it is true, whichever it is.
        assert_eq!(yogurt_with(0.0).after(&second), yogurt_with(0.0));
        assert_eq!(yogurt_with(3.0).after(&second), yogurt_with(3.0));
        // Something else is asked for once more.
        let other = yogurt_with(1.5).after(&second);
        assert_eq!(seen(&other), fell);
        assert_eq!(yogurt_with(1.5).after(&other), yogurt_with(1.5));
        // The energy of the yogurt with 3 g speaks for itself.
        let light = with(|p| p.per_100.fat = Some(0.0));
        let doubted = light.clone().after(&first);
        assert_eq!(doubted.doubts, [Doubt::MoreEnergy, Doubt::FatFell]);
        assert_eq!(light.clone().after(&doubted), light);
    }

    #[test]
    fn a_plain_yogurt_with_little_energy_is_still_not_fried() {
        let settled = |name: &str, kcal: f64| {
            let product = with(|product| {
                product.name = name.to_owned();
                product.per_100.kcal = Some(kcal);
                product.flags = Some(Flags::new());
            });
            (product.doubts.clone(), product.settled_flags().cloned())
        };
        let none = Some(Flags::new());
        assert_eq!(
            settled("Selský jogurt bílý", 30.0),
            (vec![Doubt::Energy], none)
        );
        assert_eq!(settled("Bonbony", 30.0).1, None);
        assert_eq!(settled("Selský jogurt bílý", 160.0).1, None);
    }

    #[test]
    fn a_name_kept_by_an_older_version_is_judged_by_the_next_answer() {
        let kept = |name: &str, flags: Option<Flags>, is_old: bool| {
            let mut data = serde_json::to_value(with(|product| {
                (product.name, product.flags) = (name.to_owned(), flags);
            }))
            .expect("JSON");
            if is_old {
                let kept = data.as_object_mut().expect("an object");
                kept.remove("is_name_judged").expect("a word about it");
            }
            let product: Product = serde_json::from_value(data).expect("a product");
            let is_settled = product.settled_flags().is_some();
            (is_settled, product.is_open(), product.is_to_judge())
        };
        let (none, plain) = (Some(Flags::new()), "Selský jogurt bílý");
        assert_eq!(kept(plain, None, true), (false, true, true));
        // Now it is known that there is something against it.
        assert_eq!(kept(plain, None, false), (false, true, false));
        assert_eq!(kept(plain, none, true), (true, false, false));
        // A new answer would tell nothing.
        assert_eq!(kept("Jogurt krémový", None, true), (false, true, false));
    }

    #[test]
    fn a_mistake_in_between_is_forgotten() {
        let good = || yogurt_with(3.0);
        // Butter under a wrong code, and a slip of the pen.
        let butter = || yogurt_with(62.5);
        let slip = || with(|p| p.per_100.fat = Some(62.5));
        assert_eq!(slip().doubts, [Doubt::Energy]);
        let last = |edits: &[Product]| {
            let mut edits = edits.iter().cloned();
            let first = edits.next().expect("an edit");
            edits.fold(first, |old, new| new.after(&old))
        };
        // What did not fit is never held against anything.
        for edits in [
            vec![slip(), good()],
            vec![good(), slip(), good()],
            vec![good(), slip(), slip(), good()],
        ] {
            assert_eq!(last(&edits), good());
        }
        // What fitted is, once.
        for mut edits in [
            vec![butter(), good()],
            vec![good(), butter(), good()],
            vec![good(), butter(), butter(), good()],
        ] {
            assert_eq!(last(&edits).per_100.fat_high, Some(62.5));
            edits.push(good());
            assert_eq!(last(&edits), good());
        }
        // The last good fat is remembered over an answer without any.
        let none = || with(|p| p.per_100.saturated_fat = Some(9.0));
        let fell = last(&[good(), none(), yogurt_with(0.0)]);
        assert_eq!(fell.doubts, [Doubt::FatFell]);
        assert_eq!(fell.per_100.fat_high, Some(3.0));
        // Whatever was before, the same answer twice counts as it is.
        let about = || with(|p| p.about_others = true);
        let light = || with(|p| p.per_100.fat = Some(0.0));
        let edits = [
            good(),
            butter(),
            slip(),
            about(),
            none(),
            light(),
            yogurt_with(0.0),
        ];
        let count = edits.len();
        for order in 0..count.pow(4) {
            let mut order: Vec<_> = (0..4)
                .map(|place| edits[order / count.pow(place) % count].clone())
                .collect();
            let settled = order[3].clone();
            order.push(settled.clone());
            let kept = last(&order);
            let seen = |product: &Product| (product.per_100, product.doubts.clone());
            assert_eq!(seen(&kept), seen(&settled), "{order:?}");
        }
    }

    /// Food as it is: protein, carbohydrates, fat and fibre from and to.
    const KINDS: [(&str, [(f64, f64); 4]); 14] = [
        (
            "milk and yogurt",
            [(2.8, 5.5), (3.8, 14.0), (0.0, 4.0), (0.0, 0.0)],
        ),
        (
            "quark and skyr",
            [(8.0, 13.0), (3.0, 12.0), (0.0, 9.0), (0.0, 0.0)],
        ),
        (
            "cheese",
            [(12.0, 30.0), (0.0, 3.0), (8.0, 35.0), (0.0, 0.0)],
        ),
        (
            "ham and sausages",
            [(12.0, 24.0), (0.2, 3.0), (1.0, 32.0), (0.0, 0.0)],
        ),
        ("bread", [(6.0, 11.0), (40.0, 56.0), (0.6, 6.0), (2.0, 9.0)]),
        (
            "biscuits",
            [(4.0, 9.0), (52.0, 74.0), (8.0, 28.0), (1.0, 7.0)],
        ),
        (
            "muesli and flakes",
            [(7.0, 14.0), (54.0, 72.0), (1.0, 18.0), (4.0, 11.0)],
        ),
        (
            "chocolate",
            [(4.0, 9.0), (30.0, 60.0), (28.0, 44.0), (1.0, 11.0)],
        ),
        ("sweets", [(0.0, 5.0), (75.0, 95.0), (0.0, 1.0), (0.0, 0.5)]),
        (
            "vegetables",
            [(0.5, 3.5), (1.5, 9.0), (0.0, 0.5), (0.8, 3.5)],
        ),
        (
            "pulses in a can",
            [(4.5, 8.0), (9.0, 17.0), (0.3, 2.0), (4.0, 7.5)],
        ),
        (
            "ready meals",
            [(4.0, 9.0), (8.0, 20.0), (1.0, 11.0), (0.5, 3.0)],
        ),
        (
            "sweet drinks",
            [(0.0, 0.5), (3.0, 12.0), (0.0, 0.1), (0.0, 0.3)],
        ),
        (
            "spreads and nuts",
            [(3.0, 26.0), (5.0, 30.0), (25.0, 60.0), (1.0, 9.0)],
        ),
    ];

    fn printed(grams: f64) -> f64 {
        match grams {
            ..=0.5 => 0.0,
            10.0.. => grams.round(),
            _ => tenths(grams),
        }
    }

    /// Labels of invented food with the usual rounding, some without fibre.
    fn labels(count: usize) -> impl Iterator<Item = (&'static str, Declared)> {
        let mut dice = Dice::new(7);
        (0..count).map(move |at| {
            let (kind, ranges) = KINDS[at % KINDS.len()];
            let [protein, carbs, fat, fiber] =
                ranges.map(|(from, to)| from + (to - from) * dice.share());
            let acids = if at % KINDS.len() == 0 { 0.9 } else { 0.0 };
            let kcal = protein * 4.0 + carbs * 4.0 + fat * 9.0 + fiber * 2.0 + acids * 3.0;
            // Makers take means of batches for the energy too.
            let kcal = kcal * (1.0 + dice.normal() * 0.005);
            let tells_fiber = dice.share() < 0.6;
            // A third of labels has tenths everywhere.
            let print = if dice.share() < 0.33 { tenths } else { printed };
            let per_100 = Nutrients {
                kcal: Some(kcal.round()),
                protein: Some(print(protein)),
                carbs: Some(print(carbs)),
                fat: Some(print(fat)),
                fiber: tells_fiber.then(|| print(fiber)),
                ..Nutrients::default()
            };
            (
                kind,
                Declared {
                    per_100,
                    group: kind.starts_with("pulses").then_some(Group::Legumes),
                    ..Declared::default()
                },
            )
        })
    }

    #[test]
    fn right_labels_are_seldom_doubted() {
        let count = KINDS.len() * 2000;
        let mut wrong = std::collections::BTreeMap::new();
        let mut most = 0.0_f64;
        for (kind, label) in labels(count) {
            let fat = label.per_100.fat.unwrap_or_default();
            let product = Product::new(label.clone());
            assert!(!product.doubts.contains(&Doubt::KjAsKcal));
            assert!(
                !product.doubts.contains(&Doubt::UnclearEnergy),
                "{kind}: {label:?}"
            );
            if product.doubts.contains(&Doubt::MoreEnergy) {
                *wrong.entry(kind).or_insert(0_usize) += 1;
                most = most.max(product.per_100.fat_high.unwrap_or_default() - fat);
            }
        }
        let all: usize = wrong.values().sum();
        let rate = all as f64 / count as f64;
        println!(
            "{:.2} % of {count}, by at most {most:.1} g: {wrong:?}",
            rate * 100.0
        );
        assert!(rate < 0.02, "{rate}");
        assert!(most < 3.0, "{most}");
    }

    #[test]
    fn fat_left_out_of_a_label_is_noticed() {
        // Rounding hides a little, fibre that is not told some more.
        let mut hidden = std::collections::BTreeMap::new();
        for (kind, mut label) in labels(KINDS.len() * 2000) {
            let Some(fat) = label.per_100.fat.replace(0.0) else {
                continue;
            };
            let product = Product::new(label);
            if product.doubts.is_empty() {
                let most = hidden.entry(kind).or_insert(0.0_f64);
                *most = most.max(fat);
            }
        }
        println!("these go unnoticed: {hidden:?}");
        assert!(hidden["milk and yogurt"] < 1.6, "{hidden:?}");
        assert!(hidden.values().all(|fat| *fat < 3.0), "{hidden:?}");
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

    #[test]
    fn prepared_food_says_so_and_what_its_amount_is() {
        let title = |name: &str, brand: &str| {
            let product = with(|p| {
                (p.name, p.brand) = (name.to_owned(), brand.to_owned());
                p.prepared = true;
            });
            let title = product.title(&code());
            assert!(is_called_prepared(&title), "{title}");
            title
        };
        assert_eq!(title("Polévka", "Hrnek"), "Polévka, Hrnek, po přípravě");
        assert_eq!(title("Polévka hotová", "Hrnek"), "Polévka hotová, Hrnek");
        assert_eq!(title("Kakao (Připravené)", ""), "Kakao (Připravené)");
        assert_eq!(title("Hotová směs", ""), "Hotová směs, po přípravě");
        let long = title(&"ř".repeat(200), "Luční");
        assert!(long.chars().count() == 100 && long.ends_with("…, po přípravě"));
        assert!(!is_called_prepared("Polévka k přípravě v hrnku, Hotovo"));

        let sizes = |unit, serving, package| {
            let product = with(|p| {
                (p.unit, p.serving, p.package) = (unit, Some(serving), package);
                p.prepared = true;
            });
            (product.serving, product.package)
        };
        assert_eq!(sizes(Unit::G, 250.0, Some(60.0)), (Some(250.0), None));
        // Perhaps of the powder.
        assert_eq!(sizes(Unit::G, 15.0, Some(60.0)), (None, None));
        assert_eq!(sizes(Unit::G, 15.0, None), (None, None));
        // Its package is weighed, or it is a syrup.
        assert_eq!(sizes(Unit::Ml, 200.0, None), (Some(200.0), None));
        assert_eq!(sizes(Unit::Ml, 30.0, Some(700.0)), (None, None));
    }
}
