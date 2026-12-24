//! What to eat a day: the energy by Mifflin-St Jeor, the rest from it.

use serde::{Deserialize, Serialize};

const KCAL_PER_GRAM_PROTEIN: f64 = 4.0;
const KCAL_PER_GRAM_CARBS: f64 = 4.0;
const KCAL_PER_GRAM_FAT: f64 = 9.0;
/// Shares of energy, the usual middle of what is recommended.
const PROTEIN_SHARE: f64 = 0.2;
const FAT_SHARE: f64 = 0.3;
const FIBER_PER_1000_KCAL: f64 = 14.0;
/// Body mass in a kilogram of lost weight.
pub const KCAL_PER_KG: f64 = 7700.0;
/// Within the usual 1.2 to 1.6 g per kg of weight when losing, which keeps
/// muscles.
const PROTEIN_PER_KG: f64 = 1.4;
/// Losing weight must not take the fat with it, the gallbladder and vitamins
/// need some. It is 30 % of the lowest energy of a woman, 1200 kcal, and
/// 20 % of 1800 kcal; 20 to 35 % is the range that EFSA recommends (2010).
const MIN_FAT: f64 = 40.0;
/// When losing, though the energy goes down: the adequate intake by EFSA.
const MIN_FIBER: f64 = 25.0;
/// What is healthy for nearly everybody (EFSA 2012: 0.83 g). By hand less than
/// what is computed is fine, less than this is not.
const LEAST_PROTEIN_PER_KG: f64 = 0.8;
/// The same for a weight that nobody knows: of 50 kg.
const LEAST_PROTEIN: f64 = 40.0;
/// With less the body goes over to burning fat only (EFSA 2010: 50 to 100 g).
const LEAST_CARBS: f64 = 50.0;
/// Most people eat more.
const LEAST_FIBER: f64 = 15.0;
/// The most by hand: above what even hard training asks for, and fiber above
/// what a bowel takes well.
const MOST_PROTEIN: f64 = 250.0;
const MOST_CARBS: f64 = 1000.0;
const MOST_FAT: f64 = 300.0;
const MOST_FIBER: f64 = 70.0;
/// Less than this part of the need is far too little energy for a day.
const LOW_SHARE: f64 = 2.0 / 3.0;
/// Under this it is far too little for anybody: diets with less energy are
/// only for people whom a doctor watches.
const LOW_KCAL: f64 = 800.0;
/// A target that is to take weight off is at least so many times what is far
/// too little for a day. Nobody eats the same every day: who keeps to 1.15
/// times as much gets the notice about too little food within two weeks in at
/// most 5 of 100 cases, with 1.1 it is up to 16 and with 1.03 up to 48.
const ABOVE_LOW: f64 = 1.15;
/// Bounds of the healthy body mass index.
const BMI_LOW: f64 = 18.5;
const BMI_HIGH: f64 = 25.0;
/// From here on a waist over a half of the height says nothing new. The British
/// guideline that has the half of the height, NICE NG246 "Overweight and
/// obesity management" (2025), is for adults with a lower body mass index.
/// <https://www.nice.org.uk/guidance/ng246>
const BMI_WAIST: f64 = 35.0;
/// So close to the weight where losing or gaining ends less is taken off or
/// added, bit by bit: a tenth of a kilogram must not change the target much.
pub const FADE_KG: f64 = 1.0;
/// The weight is known by the trend only, and it follows energy for weeks.
const NEAR_LOW_KG: f64 = 2.0;
/// What gaining adds a day, in kcal.
const GAINING: f64 = 300.0;
/// Only the year of birth is known, so the whole year of the 18th birthday
/// counts as before it.
const ADULT_YEARS: f64 = 19.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sex {
    Female,
    Male,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Activity {
    Sedentary,
    Light,
    Moderate,
    High,
    VeryHigh,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Goal {
    Lose,
    Keep,
    Gain,
}

/// How fast to lose weight, in kg a week. Nothing faster is offered.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(into = "f64", try_from = "f64")]
pub enum Pace {
    #[default]
    Quarter,
    Half,
}

impl Pace {
    /// Energy that it takes from the body a day.
    fn deficit(self) -> f64 {
        f64::from(self) * KCAL_PER_KG / 7.0
    }
}

impl From<Pace> for f64 {
    fn from(pace: Pace) -> Self {
        match pace {
            Pace::Quarter => 0.25,
            Pace::Half => 0.5,
        }
    }
}

impl TryFrom<f64> for Pace {
    type Error = &'static str;

    fn try_from(kg: f64) -> Result<Self, Self::Error> {
        [Self::Quarter, Self::Half]
            .into_iter()
            .find(|pace| f64::from(*pace) == kg)
            .ok_or("the pace must be 0.25 or 0.5")
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Body {
    pub sex: Sex,
    pub age: f64,
    pub height_cm: f64,
    pub weight_kg: f64,
    pub activity: Activity,
    pub goal: Goal,
    /// Only for losing.
    pub pace: Pace,
    /// Where losing or gaining ends.
    pub target_weight_kg: Option<f64>,
    /// How much more is really needed than what follows from the rest.
    pub adjustment: f64,
    /// The weight that is being kept, only for keeping it.
    pub kept_weight_kg: Option<f64>,
}

/// Energy for a day.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Energy {
    pub kcal: f64,
    /// It never goes under this, whatever the goal.
    pub least: f64,
    /// How much of a small need did not count, see `safe_need`.
    pub ignored: f64,
    /// How much lower it would be than with the need of the profile, was it
    /// not for `least_lower_target`.
    pub held: f64,
    /// What kept it from being what the goal alone would give.
    pub bound: Option<Bound>,
}

/// Values set by hand; each one that is set replaces the computed one.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Manual {
    pub kcal: Option<f64>,
    pub protein: Option<f64>,
    pub carbs: Option<f64>,
    pub fat: Option<f64>,
    pub fiber: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Target {
    pub kcal: f64,
    pub protein: f64,
    pub carbs: f64,
    pub fat: f64,
    pub fiber: f64,
    pub bounds: Bounds,
}

/// What kept a computed value from being what the goal alone would give.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Bounds {
    pub kcal: Option<Bound>,
    pub protein: Option<Bound>,
    pub carbs: Option<Bound>,
    pub fat: Option<Bound>,
    pub fiber: Option<Bound>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Bound {
    /// The least energy for anybody of that sex.
    Floor,
    /// What the body needs at rest.
    Resting,
    /// The lowest healthy weight is near.
    Underweight,
    /// The weight is under the lowest healthy one.
    UnderHealthy,
    /// The weight that the user wants is near or reached.
    TargetWeight,
    /// Nothing is taken off before adulthood.
    Minor,
    /// A value by hand that is too low to be safe.
    UnderMinimum,
    /// A value by hand that is too high to be good.
    OverMaximum,
    /// Protein follows from a healthy weight, not from all of it.
    ReferenceWeight,
    /// The least fat.
    Minimum,
    /// A proposal goes there only by steps.
    Step,
    /// Losing never takes it so near to what is far too little for a day.
    TooLittle,
    /// The limit of the diet for a day.
    Diet,
}

impl Bound {
    /// Is it the lowest target for losing that there is?
    pub fn is_lowest(self) -> bool {
        matches!(self, Self::Floor | Self::Resting | Self::TooLittle)
    }
}

/// What is sensible to set by hand.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Range {
    pub least: f64,
    pub most: f64,
}

impl Range {
    pub fn bound(&self, value: f64) -> Option<Bound> {
        if value < self.least {
            Some(Bound::UnderMinimum)
        } else {
            (value > self.most).then_some(Bound::OverMaximum)
        }
    }
}

/// The same for each value of a day.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ByHand {
    pub kcal: Range,
    pub protein: Range,
    pub carbs: Range,
    pub fat: Range,
    pub fiber: Range,
}

impl ByHand {
    /// Without a `body` only what holds for everybody of that sex.
    pub fn new(body: Option<&Body>, sex: Option<Sex>, fat_limit: Option<f64>) -> Self {
        let range = |least, most| Range { least, most };
        let protein = body.map_or(LEAST_PROTEIN, |body| {
            (body.protein_weight() * LEAST_PROTEIN_PER_KG).round()
        });
        Self {
            // Its highest value has nothing to do with the person.
            kcal: range(
                body.map_or_else(|| lowest_energy(sex), Body::least_by_hand),
                f64::INFINITY,
            ),
            protein: range(protein, MOST_PROTEIN),
            carbs: range(LEAST_CARBS, MOST_CARBS),
            fat: range(
                fat_limit.map_or(MIN_FAT, |limit| limit.min(MIN_FAT)),
                MOST_FAT,
            ),
            fiber: range(LEAST_FIBER, MOST_FIBER),
        }
    }
}

/// Values are estimates: a little over the target is still in it.
const ENERGY_TOLERANCE: f64 = 1.05;

pub fn is_over_target(kcal: f64, target: f64) -> bool {
    kcal > target * ENERGY_TOLERANCE
}

/// Under this a day of who usually needs `usual` has far too little energy.
pub fn far_too_little(usual: f64) -> f64 {
    (usual * LOW_SHARE).max(LOW_KCAL).round()
}

/// Of a healthy person, in kg, rounded up to tenths.
pub fn lowest_healthy_weight(height_cm: f64) -> f64 {
    // Without the noise of binary numbers above an exact tenth.
    (weight_at(BMI_LOW, height_cm) * 10.0 - 1e-6).ceil() / 10.0
}

/// Does the waist next to the height tell anything about this person? Not about
/// the young, nor about the thin, who should not try to have it smaller.
pub fn waist_tells(age: f64, height_cm: f64, weight_kg: f64) -> bool {
    let healthy = weight_at(BMI_LOW, height_cm)..weight_at(BMI_WAIST, height_cm);
    !is_minor(age) && healthy.contains(&weight_kg)
}

pub fn is_minor(age: f64) -> bool {
    age < ADULT_YEARS
}

/// Less is not safe for anybody of that sex.
fn lowest_energy(sex: Option<Sex>) -> f64 {
    match sex {
        Some(Sex::Male) => 1500.0,
        Some(Sex::Female) | None => 1200.0,
    }
}

fn weight_at(bmi: f64, height_cm: f64) -> f64 {
    bmi * (height_cm / 100.0).powi(2)
}

/// The part that is left when the end is so many kilograms away.
fn faded(kg: f64) -> f64 {
    (kg / FADE_KG).clamp(0.0, 1.0)
}

impl Body {
    fn is_losing(&self) -> bool {
        self.goal == Goal::Lose
    }

    fn rest(&self) -> f64 {
        let sex = match self.sex {
            Sex::Female => -161.0,
            Sex::Male => 5.0,
        };
        10.0 * self.weight_kg + 6.25 * self.height_cm - 5.0 * self.age + sex
    }

    /// Energy that keeps the weight.
    fn need(&self) -> f64 {
        self.usual_need() + self.adjustment
    }

    /// `need`, but never less than usual for the young and the thin, whatever
    /// the goal: a diary with holes looks like a small need, and here that
    /// would harm. Near the lowest healthy weight it comes bit by bit.
    fn safe_need(&self, need: f64) -> f64 {
        let less = (self.usual_need() - need).max(0.0);
        need + less * (1.0 - self.trust_in_less())
    }

    /// Which part of a need lower than usual counts.
    fn trust_in_less(&self) -> f64 {
        if self.is_minor() {
            0.0
        } else {
            self.above_healthy()
        }
    }

    /// Why a small need does not count, or not all of it.
    fn why_not_less(&self) -> Bound {
        if self.is_minor() {
            Bound::Minor
        } else if self.is_under_healthy() {
            Bound::UnderHealthy
        } else {
            Bound::Underweight
        }
    }

    /// The part that is left of the last kilogram above the lowest healthy
    /// weight.
    fn above_healthy(&self) -> f64 {
        faded(self.weight_kg - weight_at(BMI_LOW, self.height_cm))
    }

    /// Energy that keeps the weight of most people like this one.
    pub fn usual_need(&self) -> f64 {
        let factor = match self.activity {
            Activity::Sedentary => 1.2,
            Activity::Light => 1.375,
            Activity::Moderate => 1.55,
            Activity::High => 1.725,
            Activity::VeryHigh => 1.9,
        };
        self.rest() * factor
    }

    fn is_under_healthy(&self) -> bool {
        self.weight_kg < weight_at(BMI_LOW, self.height_cm)
    }

    fn is_minor(&self) -> bool {
        is_minor(self.age)
    }

    /// The least energy that is safe, in whole tens, and why it is so much.
    fn least(&self) -> (f64, Bound) {
        let (rest, floor) = (self.rest(), lowest_energy(Some(self.sex)));
        let (least, by) = if rest > floor {
            (rest, Bound::Resting)
        } else {
            (floor, Bound::Floor)
        };
        ((least / 10.0).ceil() * 10.0, by)
    }

    /// The least that a target is made lower to, in whole tens. Who keeps to
    /// it must not be told that it is too little.
    pub fn least_lower_target(&self) -> f64 {
        (far_too_little(self.usual_need()) * ABOVE_LOW / 10.0).ceil() * 10.0
    }

    /// The least that may be set by hand. Losing is not for the young, nor
    /// for the thin.
    fn least_by_hand(&self) -> f64 {
        let (least, _) = self.least();
        if self.is_losing() && (self.is_minor() || self.is_under_healthy()) {
            least.max((self.safe_need(self.need()) / 10.0).floor() * 10.0)
        } else {
            least
        }
    }

    fn kcal(&self) -> (f64, Option<Bound>) {
        let energy = self.energy(self.need());
        (energy.kcal, energy.bound)
    }

    /// The target for the goal when `need` keeps the weight.
    pub fn energy(&self, need: f64) -> Energy {
        let (change, bound) = self.change();
        let safe = self.safe_need(need);
        let kcal = safe + change;
        let (least, by) = self.least();
        let (lowest, by) = if self.is_losing() && self.least_lower_target() > least {
            (self.least_lower_target(), Bound::TooLittle)
        } else {
            (least, by)
        };
        // What `lowest` adds above `least`; the target of the profile may
        // have some of it already.
        let added = |need: f64| lowest - (self.safe_need(need) + change).clamp(least, lowest);
        Energy {
            kcal: (kcal / 10.0).round().max(lowest / 10.0) * 10.0,
            least,
            ignored: safe - need,
            held: (added(need) - added(self.need())).max(0.0),
            // Being too thin matters more than what the number came from.
            bound: if kcal < lowest && bound != Some(Bound::UnderHealthy) {
                Some(by)
            } else {
                bound.or_else(|| (safe > need).then(|| self.why_not_less()))
            },
        }
    }

    /// The adjustment that makes the target `kcal`.
    pub fn adjustment_for(&self, kcal: f64) -> f64 {
        let adjustment = kcal - self.usual_need() - self.change().0;
        let trust = self.trust_in_less();
        if adjustment < 0.0 && trust > 0.0 {
            adjustment / trust
        } else {
            adjustment
        }
    }

    /// Not the young, nor anybody under or near the lowest healthy weight.
    pub fn may_eat_less(&self) -> bool {
        let low = weight_at(BMI_LOW, self.height_cm);
        !self.is_minor() && self.weight_kg > low + NEAR_LOW_KG
    }

    /// Energy that the goal wants to put in the body a day, negative when it
    /// is to be taken from it.
    pub fn wanted_change(&self) -> f64 {
        self.change().0
    }

    /// What the goal adds to the need, and what made it less.
    fn change(&self) -> (f64, Option<Bound>) {
        let target = self.target_weight_kg;
        match self.goal {
            Goal::Keep => (self.back_to_kept(), None),
            Goal::Gain => {
                let part = target.map_or(1.0, |target| faded(target - self.weight_kg));
                (GAINING * part, (part < 1.0).then_some(Bound::TargetWeight))
            }
            Goal::Lose if self.is_minor() => (0.0, Some(Bound::Minor)),
            Goal::Lose if self.is_under_healthy() => (0.0, Some(Bound::UnderHealthy)),
            Goal::Lose => {
                let healthy = self.above_healthy();
                let wanted = target.map_or(1.0, |target| faded(self.weight_kg - target));
                let (part, by) = if healthy < wanted {
                    (healthy, Bound::Underweight)
                } else {
                    (wanted, Bound::TargetWeight)
                };
                (-self.pace.deficit() * part, (part < 1.0).then_some(by))
            }
        }
    }

    /// Who keeps a weight gets the energy for that one, not for the present one:
    /// it slowly leads back. Never faster than the slowest pace of losing, and
    /// nothing is taken from the young nor near the lowest healthy weight.
    fn back_to_kept(&self) -> f64 {
        let Some(weight_kg) = self.kept_weight_kg else {
            return 0.0;
        };
        let kept = Self { weight_kg, ..*self };
        let change = kept.usual_need() - self.usual_need();
        let least = -Pace::Quarter.deficit() * self.trust_in_less();
        change.clamp(least, GAINING)
    }

    /// Protein by weight, for losing.
    fn protein(&self) -> (f64, Option<Bound>) {
        let weight = self.protein_weight();
        let bound = (self.weight_kg > weight).then_some(Bound::ReferenceWeight);
        ((weight * PROTEIN_PER_KG).round(), bound)
    }

    /// The weight that protein follows from.
    fn protein_weight(&self) -> f64 {
        self.weight_kg.min(weight_at(BMI_HIGH, self.height_cm))
    }
}

/// The target for a day, `None` when there is nothing to base the energy on.
/// Computed fat stays within `fat_limit` (of the diet) and carbohydrates take
/// what is left of the energy. A value set by hand out of its range `by_hand`
/// holds, but not without a warning.
pub fn target(
    body: Option<&Body>,
    manual: &Manual,
    by_hand: &ByHand,
    fat_limit: Option<f64>,
) -> Option<Target> {
    let set = |value: Option<f64>, range: Range| value.map(|value| (value, range.bound(value)));
    let (kcal, kcal_bound) = set(manual.kcal, by_hand.kcal).or_else(|| body.map(Body::kcal))?;
    let losing = body.filter(|body| body.is_losing());
    let (protein, protein_bound) = set(manual.protein, by_hand.protein).unwrap_or_else(|| {
        let share = (kcal * PROTEIN_SHARE / KCAL_PER_GRAM_PROTEIN).round();
        losing
            .map(Body::protein)
            .filter(|(grams, _)| *grams > share)
            .unwrap_or((share, None))
    });
    let (fat, fat_bound) =
        set(manual.fat, by_hand.fat).unwrap_or_else(|| computed_fat(kcal, fat_limit));
    let (carbs, carbs_bound) = set(manual.carbs, by_hand.carbs).unwrap_or_else(|| {
        let left = kcal - protein * KCAL_PER_GRAM_PROTEIN - fat * KCAL_PER_GRAM_FAT;
        ((left / KCAL_PER_GRAM_CARBS).round().max(0.0), None)
    });
    let (fiber, fiber_bound) = set(manual.fiber, by_hand.fiber).unwrap_or_else(|| {
        let share = (kcal * FIBER_PER_1000_KCAL / 1000.0).round();
        let least = losing.map_or(0.0, |_| MIN_FIBER);
        (share.max(least), None)
    });
    Some(Target {
        kcal,
        protein,
        carbs,
        fat,
        fiber,
        bounds: Bounds {
            kcal: kcal_bound,
            protein: protein_bound,
            carbs: carbs_bound,
            fat: fat_bound,
            fiber: fiber_bound,
        },
    })
}

fn computed_fat(kcal: f64, limit: Option<f64>) -> (f64, Option<Bound>) {
    let share = (kcal * FAT_SHARE / KCAL_PER_GRAM_FAT).round();
    let fat = share.max(MIN_FAT);
    match limit {
        Some(limit) if limit < fat => (limit, Some(Bound::Diet)),
        _ => (fat, (fat > share).then_some(Bound::Minimum)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BODY: Body = Body {
        sex: Sex::Male,
        age: 40.0,
        height_cm: 180.0,
        weight_kg: 80.0,
        activity: Activity::Moderate,
        goal: Goal::Keep,
        pace: Pace::Quarter,
        target_weight_kg: None,
        adjustment: 0.0,
        kept_weight_kg: None,
    };

    const NOTHING: Manual = Manual {
        kcal: None,
        protein: None,
        carbs: None,
        fat: None,
        fiber: None,
    };

    fn of(body: Body) -> Target {
        target(Some(&body), &NOTHING, None).expect("a target")
    }

    /// The energy and what bounded it.
    fn kcal(body: Body) -> (f64, Option<Bound>) {
        let target = of(body);
        (target.kcal, target.bounds.kcal)
    }

    fn target(body: Option<&Body>, manual: &Manual, limit: Option<f64>) -> Option<Target> {
        super::target(body, manual, &ByHand::new(body, None, limit), limit)
    }

    #[test]
    fn keeping_a_weight_leads_slowly_back_to_it() {
        // 10 kcal a kilogram at rest, 1.55 times as much with this activity.
        let keeps = |kept: Option<f64>, weight_kg: f64| {
            let body = Body {
                kept_weight_kg: kept,
                weight_kg,
                ..BODY
            };
            kcal(body)
        };
        let (at_it, _) = keeps(None, 80.0);
        assert_eq!(keeps(Some(80.0), 80.0), (at_it, None));
        assert_eq!(keeps(Some(80.0), 83.0), (at_it, None));
        assert_eq!(keeps(Some(80.0), 78.0), (at_it, None));
        // Never faster than a quarter of a kilogram a week.
        assert_eq!(keeps(Some(80.0), 120.0).0, keeps(None, 120.0).0 - 270.0);
        // Nor when the height says by now that it is too little: 60 kg at 180 cm.
        assert_eq!(keeps(Some(58.0), 59.0), keeps(None, 59.0));
        assert!(keeps(Some(60.0), 58.0).0 > keeps(None, 58.0).0);
        // Nothing is taken from the young.
        let young = Body {
            age: 17.0,
            weight_kg: 83.0,
            ..BODY
        };
        let kept = Body {
            kept_weight_kg: Some(80.0),
            ..young
        };
        assert_eq!(kcal(kept).0, kcal(young).0);
    }

    #[test]
    fn losing_fades_out_at_the_target_weight() {
        // Needs 2681.5 kcal at 80 kg, 15.5 kcal less for each kilogram.
        let at = |weight_kg, pace| {
            kcal(Body {
                goal: Goal::Lose,
                pace,
                weight_kg,
                target_weight_kg: Some(80.0),
                ..BODY
            })
        };
        let end = Some(Bound::TargetWeight);
        assert_eq!(at(81.0, Pace::Half), (2150.0, None));
        assert_eq!(at(80.5, Pace::Half), (2410.0, end));
        assert_eq!(at(80.0, Pace::Half), (2680.0, end));
        assert_eq!(at(70.0, Pace::Half), (2530.0, end));
        for tenths in 780..830 {
            let weight = f64::from(tenths) / 10.0;
            let step = at(weight + 0.1, Pace::Half).0 - at(weight, Pace::Half).0;
            assert!(step.abs() <= 60.0, "{weight} {step}");
        }
        let gain = |weight_kg| {
            kcal(Body {
                goal: Goal::Gain,
                weight_kg,
                target_weight_kg: Some(80.0),
                ..BODY
            })
        };
        assert_eq!(gain(80.0), (2680.0, end));
        assert_eq!(gain(79.0), (2970.0, None));
    }

    #[test]
    fn nothing_is_taken_off_before_adulthood() {
        let young = |age| Body {
            age,
            goal: Goal::Lose,
            ..BODY
        };
        // Needs 2852 kcal.
        assert_eq!(kcal(young(18.0)), (2850.0, Some(Bound::Minor)));
        assert_eq!(young(18.0).least_by_hand(), 2850.0);
        assert_eq!(kcal(young(19.0)), (2570.0, None));
        assert_eq!(young(19.0).least_by_hand(), 1840.0);
    }

    #[test]
    fn too_little_by_hand_is_told() {
        let by_hand = |kcal| {
            let manual = Manual {
                kcal: Some(kcal),
                ..NOTHING
            };
            let target = target(Some(&BODY), &manual, None);
            target.expect("a target").bounds.kcal
        };
        // Rest 1730 kcal.
        assert_eq!(by_hand(1730.0), None);
        assert_eq!(by_hand(1720.0), Some(Bound::UnderMinimum));
    }

    #[test]
    fn odd_values_by_hand_are_told() {
        let bounds = |body: Option<&Body>, limit, [protein, carbs, fat, fiber]: [f64; 4]| {
            let manual = Manual {
                kcal: Some(2000.0),
                protein: Some(protein),
                carbs: Some(carbs),
                fat: Some(fat),
                fiber: Some(fiber),
            };
            let bounds = target(body, &manual, limit).expect("a target").bounds;
            [bounds.protein, bounds.carbs, bounds.fat, bounds.fiber]
        };
        let (under, over) = (Some(Bound::UnderMinimum), Some(Bound::OverMaximum));
        // 0.8 g for each of 80 kg.
        let body = Some(&BODY);
        assert_eq!(bounds(body, None, [64.0, 50.0, 40.0, 15.0]), [None; 4]);
        assert_eq!(bounds(body, None, [250.0, 1000.0, 300.0, 70.0]), [None; 4]);
        assert_eq!(bounds(body, None, [63.0, 49.0, 39.0, 14.0]), [under; 4]);
        assert_eq!(bounds(body, None, [251.0, 1001.0, 301.0, 71.0]), [over; 4]);
        // The diet lowers the least fat, never raises it.
        let fat = |limit, fat| bounds(None, Some(limit), [40.0, 50.0, fat, 15.0]);
        assert_eq!(fat(30.0, 30.0), [None; 4]);
        assert_eq!(fat(30.0, 29.0), [None, None, under, None]);
        assert_eq!(fat(50.0, 40.0), [None; 4]);
    }

    #[test]
    fn being_too_thin_is_told_before_anything_else() {
        let thin = |weight_kg| Body {
            sex: Sex::Female,
            height_cm: 170.0,
            weight_kg,
            activity: Activity::Sedentary,
            goal: Goal::Lose,
            target_weight_kg: Some(53.5),
            ..BODY
        };
        // BMI 16.9.
        let (_, bound) = kcal(thin(48.9));
        assert_eq!(bound, Some(Bound::UnderHealthy));
        let tiny = Body {
            age: 80.0,
            height_cm: 150.0,
            weight_kg: 38.0,
            ..thin(38.0)
        };
        assert_eq!(kcal(tiny), (1200.0, Some(Bound::UnderHealthy)));
        // By hand not less than what keeps the weight: 1190.5 kcal at rest, times 1.2.
        assert_eq!(thin(48.9).least_by_hand(), 1420.0);
        assert_eq!(thin(53.6).least_by_hand(), 1240.0);
        assert_eq!(kcal(thin(53.6)).1, Some(Bound::TargetWeight));
        let without = Body {
            target_weight_kg: None,
            ..thin(53.6)
        };
        assert_eq!(kcal(without).1, Some(Bound::Underweight));
        let young = Body {
            age: 17.0,
            ..thin(48.9)
        };
        assert_eq!(kcal(young).1, Some(Bound::Minor));
    }

    #[test]
    fn what_is_computed_may_be_set_by_hand() {
        for (goal, age) in [Goal::Lose, Goal::Keep, Goal::Gain]
            .into_iter()
            .flat_map(|goal| [17.0, 40.0].map(|age| (goal, age)))
        {
            for (tenths, adjustment) in (400..700)
                .step_by(3)
                .flat_map(|kg| [-1000.0, -203.0, 0.0, 204.0].map(|more| (kg, more)))
            {
                let body = Body {
                    sex: Sex::Female,
                    age,
                    height_cm: 170.0,
                    weight_kg: f64::from(tenths) / 10.0,
                    activity: Activity::Light,
                    goal,
                    adjustment,
                    ..BODY
                };
                let (computed, _) = kcal(body);
                assert!(computed >= body.least_by_hand(), "{body:?} {computed}");
            }
        }
    }

    #[test]
    fn a_small_need_does_not_count_where_nothing_is_taken_off() {
        let woman = |weight_kg, adjustment| Body {
            sex: Sex::Female,
            height_cm: 170.0,
            weight_kg,
            activity: Activity::Light,
            goal: Goal::Lose,
            adjustment,
            ..BODY
        };
        // BMI 18.0; a higher need counts.
        let usual = kcal(woman(52.0, 0.0));
        assert_eq!(usual, (1680.0, Some(Bound::UnderHealthy)));
        assert_eq!(kcal(woman(52.0, -200.0)), usual);
        assert_eq!(kcal(woman(52.0, 200.0)).0, 1880.0);
        // Whatever the goal is.
        let with = |goal, weight_kg| {
            let body = Body {
                goal,
                ..woman(weight_kg, -200.0)
            };
            kcal(body).0
        };
        assert_eq!(with(Goal::Keep, 52.0), 1680.0);
        assert_eq!(with(Goal::Gain, 52.0), 1980.0);
        // Without a jump at 53.465 kg, and fully from a kilogram above.
        for tenths in 525..560 {
            let at = |tenths: i32| kcal(woman(f64::from(tenths) / 10.0, -200.0)).0;
            let step = at(tenths + 1) - at(tenths);
            assert!(step.abs() <= 60.0, "{tenths} {step}");
            let kg = f64::from(tenths) / 10.0;
            assert!(with(Goal::Keep, kg) >= with(Goal::Lose, kg), "{kg}");
            let step = with(Goal::Keep, kg + 0.1) - with(Goal::Keep, kg);
            assert!(step.abs() <= 40.0, "{kg} {step}");
        }
        let above = |adjustment| kcal(woman(54.5, adjustment)).0;
        assert_eq!(above(0.0) - above(-100.0), 100.0);
        // What is accepted comes out, also in between.
        let near = woman(54.0, 0.0);
        let adjustment = near.adjustment_for(1500.0);
        assert_eq!(kcal(woman(54.0, adjustment)).0, 1500.0);
    }

    #[test]
    fn computes_energy_and_splits_it() {
        // Rest 1730 kcal, times 1.55.
        let target = target(Some(&BODY), &Manual::default(), None).expect("a target");
        assert_eq!(target.kcal, 2680.0);
        assert_eq!(
            (target.protein, target.fat, target.fiber),
            (134.0, 89.0, 38.0)
        );
        let sum = target.protein * 4.0 + target.carbs * 4.0 + target.fat * 9.0;
        assert!((sum - target.kcal).abs() < 5.0, "{sum}");
    }

    #[test]
    fn losing_weight_stops_at_a_floor() {
        let small = Body {
            sex: Sex::Female,
            age: 70.0,
            height_cm: 150.0,
            weight_kg: 45.0,
            activity: Activity::Sedentary,
            goal: Goal::Lose,
            pace: Pace::Quarter,
            target_weight_kg: None,
            adjustment: 0.0,
            kept_weight_kg: None,
        };
        // Rest 876.5 kcal.
        let target = of(small);
        assert_eq!(
            (target.kcal, target.bounds.kcal),
            (1200.0, Some(Bound::Floor))
        );
        assert_eq!((target.fat, target.bounds.fat), (40.0, None));
    }

    #[test]
    fn the_pace_gives_the_energy() {
        // Needs 2681.5 kcal.
        for (pace, kcal) in [(Pace::Quarter, 2410.0), (Pace::Half, 2130.0)] {
            let target = of(Body {
                goal: Goal::Lose,
                pace,
                ..BODY
            });
            assert_eq!((target.kcal, target.bounds.kcal), (kcal, None));
        }
        assert_eq!(serde_json::from_str::<Pace>("0.5").ok(), Some(Pace::Half));
        assert!(serde_json::from_str::<Pace>("1").is_err());
    }

    #[test]
    fn the_real_need_moves_the_target_but_not_the_floors() {
        let losing = Body {
            goal: Goal::Lose,
            ..BODY
        };
        let adjusted = |kcal| {
            let adjustment = losing.adjustment_for(kcal);
            of(Body {
                adjustment,
                ..losing
            })
        };
        assert_eq!(adjusted(2250.0).kcal, 2250.0);
        // Under 1788 kcal is far too little.
        let low = adjusted(1500.0);
        assert_eq!(
            (low.kcal, low.bounds.kcal),
            (2060.0, Some(Bound::TooLittle))
        );
    }

    #[test]
    fn losing_stays_above_too_little() {
        let losing = Body {
            sex: Sex::Female,
            age: 70.0,
            height_cm: 155.0,
            weight_kg: 67.3,
            activity: Activity::Moderate,
            goal: Goal::Lose,
            pace: Pace::Half,
            ..BODY
        };
        // Needs 1754 kcal, so under 1169 is far too little.
        assert_eq!(kcal(losing), (1350.0, Some(Bound::TooLittle)));
        let slower = Body {
            pace: Pace::Quarter,
            ..losing
        };
        assert_eq!(kcal(slower), (1480.0, None));
        // By hand it may be what is safe.
        assert_eq!(losing.least_by_hand(), 1200.0);
        for activity in [Activity::Sedentary, Activity::Light, Activity::VeryHigh] {
            for kg in 50..150 {
                let body = Body {
                    weight_kg: f64::from(kg),
                    activity,
                    ..losing
                };
                let low = far_too_little(body.usual_need());
                assert!(kcal(body).0 >= low * ABOVE_LOW, "{body:?}");
            }
        }
    }

    #[test]
    fn losing_never_goes_under_the_resting_need_or_from_too_little() {
        let sitting = Body {
            activity: Activity::Sedentary,
            goal: Goal::Lose,
            pace: Pace::Half,
            ..BODY
        };
        // Rest 1730 kcal, needs 2076 kcal.
        let target = of(sitting);
        assert_eq!(
            (target.kcal, target.bounds.kcal),
            (1730.0, Some(Bound::Resting))
        );
        // Rest 1732.5 kcal is rounded up.
        assert_eq!(
            of(Body {
                age: 39.5,
                ..sitting
            })
            .kcal,
            1740.0
        );

        let thin = Body {
            weight_kg: 59.0,
            goal: Goal::Lose,
            ..BODY
        };
        let target = of(thin);
        assert_eq!(target.bounds.kcal, Some(Bound::UnderHealthy));
        assert_eq!(
            target.kcal,
            of(Body {
                goal: Goal::Keep,
                ..thin
            })
            .kcal
        );
    }

    #[test]
    fn losing_needs_more_protein_and_fiber() {
        let losing = Body {
            sex: Sex::Female,
            height_cm: 170.0,
            weight_kg: 65.0,
            activity: Activity::Light,
            goal: Goal::Lose,
            ..BODY
        };
        let target = of(losing);
        assert_eq!((target.protein, target.bounds.protein), (91.0, None));
        assert_eq!(target.fiber, 25.0);
        // By 72.25 kg, which is BMI 25.
        let heavy = Body {
            weight_kg: 100.0,
            activity: Activity::Sedentary,
            ..losing
        };
        let target = of(heavy);
        let expected = (101.0, Some(Bound::ReferenceWeight));
        assert_eq!((target.protein, target.bounds.protein), expected);
        // A fifth of the energy is more than the weight asks for.
        let active = Body {
            weight_kg: 60.0,
            activity: Activity::VeryHigh,
            ..losing
        };
        assert!(of(active).protein > 60.0 * 1.4);
        let manual = Manual {
            protein: Some(70.0),
            fiber: Some(20.0),
            ..NOTHING
        };
        let target = super::target(Some(&heavy), &manual, &ByHand::new(None, None, None), None)
            .expect("a target");
        assert_eq!((target.protein, target.bounds.protein), (70.0, None));
        assert_eq!(target.fiber, 20.0);
    }

    #[test]
    fn fat_has_a_minimum_that_only_the_diet_lowers() {
        let little = Manual {
            kcal: Some(1000.0),
            ..NOTHING
        };
        let fat = |limit| {
            let target = target(None, &little, limit).expect("a target");
            (target.fat, target.bounds.fat)
        };
        assert_eq!(fat(None), (40.0, Some(Bound::Minimum)));
        assert_eq!(fat(Some(50.0)), (40.0, Some(Bound::Minimum)));
        assert_eq!(fat(Some(30.0)), (30.0, Some(Bound::Diet)));
    }

    #[test]
    fn knows_the_lowest_healthy_weight() {
        assert_eq!(lowest_healthy_weight(170.0), 53.5);
        // Exactly 74 kg.
        assert_eq!(lowest_healthy_weight(200.0), 74.0);
    }

    #[test]
    fn manual_values_and_the_diet_come_first() {
        let manual = Manual {
            kcal: Some(2000.0),
            protein: Some(90.0),
            ..Manual::default()
        };
        let target = target(None, &manual, Some(50.0)).expect("a target");
        assert_eq!(
            (target.kcal, target.protein, target.fat),
            (2000.0, 90.0, 50.0)
        );
        assert_eq!(target.carbs, 298.0);
    }

    #[test]
    fn nothing_known_means_no_target() {
        assert_eq!(target(None, &Manual::default(), None), None);
    }
}
