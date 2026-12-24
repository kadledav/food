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
const KCAL_PER_KG: f64 = 7700.0;
/// Within the usual 1.2 to 1.6 g per kg of weight when losing, which keeps
/// muscles.
const PROTEIN_PER_KG: f64 = 1.4;
/// Losing weight must not take the fat with it, the gallbladder and vitamins
/// need some. It is 30 % of the lowest energy of a woman, 1200 kcal, and
/// 20 % of 1800 kcal; 20 to 35 % is the range that EFSA recommends (2010).
const MIN_FAT: f64 = 40.0;
/// When losing, though the energy goes down: the adequate intake by EFSA.
const MIN_FIBER: f64 = 25.0;
/// Bounds of the healthy body mass index.
const BMI_LOW: f64 = 18.5;
const BMI_HIGH: f64 = 25.0;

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
    pub fat: Option<Bound>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Bound {
    /// The least energy for anybody of that sex.
    Floor,
    /// What the body needs at rest.
    Resting,
    /// There is nothing to lose.
    Underweight,
    /// Protein follows from a healthy weight, not from all of it.
    ReferenceWeight,
    /// The least fat.
    Minimum,
    /// The limit of the diet for a day.
    Diet,
}

/// Of a healthy person, in kg, rounded up to tenths.
pub fn lowest_healthy_weight(height_cm: f64) -> f64 {
    // Without the noise of binary numbers above an exact tenth.
    (weight_at(BMI_LOW, height_cm) * 10.0 - 1e-6).ceil() / 10.0
}

fn weight_at(bmi: f64, height_cm: f64) -> f64 {
    bmi * (height_cm / 100.0).powi(2)
}

impl Body {
    fn is_losing(&self) -> bool {
        self.goal == Goal::Lose
    }

    /// Energy for a day and what bounded it.
    fn kcal(&self) -> (f64, Option<Bound>) {
        let (sex, floor) = match self.sex {
            Sex::Female => (-161.0, 1200.0),
            Sex::Male => (5.0, 1500.0),
        };
        let rest = 10.0 * self.weight_kg + 6.25 * self.height_cm - 5.0 * self.age + sex;
        let factor = match self.activity {
            Activity::Sedentary => 1.2,
            Activity::Light => 1.375,
            Activity::Moderate => 1.55,
            Activity::High => 1.725,
            Activity::VeryHigh => 1.9,
        };
        let underweight = self.weight_kg < weight_at(BMI_LOW, self.height_cm);
        let (change, bound) = match self.goal {
            Goal::Lose if underweight => (0.0, Some(Bound::Underweight)),
            Goal::Lose => (-f64::from(self.pace) * KCAL_PER_KG / 7.0, None),
            Goal::Keep => (0.0, None),
            Goal::Gain => (300.0, None),
        };
        let kcal = rest * factor + change;
        let (least, by) = if rest > floor {
            (rest, Bound::Resting)
        } else {
            (floor, Bound::Floor)
        };
        let least = (least / 10.0).ceil() * 10.0;
        let bound = if kcal < least { Some(by) } else { bound };
        ((kcal / 10.0).round().max(least / 10.0) * 10.0, bound)
    }

    /// Protein by weight, for losing.
    fn protein(&self) -> (f64, Option<Bound>) {
        let reference = weight_at(BMI_HIGH, self.height_cm);
        let bound = (self.weight_kg > reference).then_some(Bound::ReferenceWeight);
        let grams = self.weight_kg.min(reference) * PROTEIN_PER_KG;
        (grams.round(), bound)
    }
}

/// The target for a day, `None` when there is nothing to base the energy on.
/// Computed fat stays within `fat_limit` (of the diet) and carbohydrates take
/// what is left of the energy.
pub fn target(body: Option<&Body>, manual: &Manual, fat_limit: Option<f64>) -> Option<Target> {
    let set = |value: f64| (value, None);
    let (kcal, kcal_bound) = manual.kcal.map(set).or_else(|| body.map(Body::kcal))?;
    let losing = body.filter(|body| body.is_losing());
    let (protein, protein_bound) = manual.protein.map_or_else(
        || {
            let share = (kcal * PROTEIN_SHARE / KCAL_PER_GRAM_PROTEIN).round();
            losing
                .map(Body::protein)
                .filter(|(grams, _)| *grams > share)
                .unwrap_or((share, None))
        },
        set,
    );
    let (fat, fat_bound) = manual
        .fat
        .map_or_else(|| computed_fat(kcal, fat_limit), set);
    let carbs = manual.carbs.unwrap_or_else(|| {
        let left = kcal - protein * KCAL_PER_GRAM_PROTEIN - fat * KCAL_PER_GRAM_FAT;
        (left / KCAL_PER_GRAM_CARBS).round().max(0.0)
    });
    let fiber = manual.fiber.unwrap_or_else(|| {
        let share = (kcal * FIBER_PER_1000_KCAL / 1000.0).round();
        if losing.is_some() {
            share.max(MIN_FIBER)
        } else {
            share
        }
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
            fat: fat_bound,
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
        assert_eq!(target.bounds.kcal, Some(Bound::Underweight));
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
        let target = of(active);
        assert!(target.protein > 60.0 * 1.4, "{target:?}");
        let manual = Manual {
            protein: Some(70.0),
            fiber: Some(20.0),
            ..NOTHING
        };
        let target = super::target(Some(&heavy), &manual, None).expect("a target");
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
