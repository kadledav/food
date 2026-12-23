//! What to eat a day: the energy by Mifflin-St Jeor, the rest from it.

use serde::{Deserialize, Serialize};

const KCAL_PER_GRAM_PROTEIN: f64 = 4.0;
const KCAL_PER_GRAM_CARBS: f64 = 4.0;
const KCAL_PER_GRAM_FAT: f64 = 9.0;
/// Shares of energy, the usual middle of what is recommended.
const PROTEIN_SHARE: f64 = 0.2;
const FAT_SHARE: f64 = 0.3;
const FIBER_PER_1000_KCAL: f64 = 14.0;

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

#[derive(Debug, Clone, Copy)]
pub struct Body {
    pub sex: Sex,
    pub age: f64,
    pub height_cm: f64,
    pub weight_kg: f64,
    pub activity: Activity,
    pub goal: Goal,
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
}

impl Body {
    fn kcal(&self) -> f64 {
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
        let change = match self.goal {
            Goal::Lose => -500.0,
            Goal::Keep => 0.0,
            Goal::Gain => 300.0,
        };
        let kcal = (rest * factor + change).max(floor);
        (kcal / 10.0).round() * 10.0
    }
}

/// The target for a day, `None` when there is nothing to base the energy on.
/// Computed fat stays within `fat_limit` (of the diet) and carbohydrates take
/// what is left of the energy.
pub fn target(body: Option<&Body>, manual: &Manual, fat_limit: Option<f64>) -> Option<Target> {
    let kcal = manual.kcal.or_else(|| body.map(Body::kcal))?;
    let protein = manual
        .protein
        .unwrap_or((kcal * PROTEIN_SHARE / KCAL_PER_GRAM_PROTEIN).round());
    let fat = manual.fat.unwrap_or_else(|| {
        let share = (kcal * FAT_SHARE / KCAL_PER_GRAM_FAT).round();
        fat_limit.map_or(share, |limit| share.min(limit))
    });
    let carbs = manual.carbs.unwrap_or_else(|| {
        let left = kcal - protein * KCAL_PER_GRAM_PROTEIN - fat * KCAL_PER_GRAM_FAT;
        (left / KCAL_PER_GRAM_CARBS).round().max(0.0)
    });
    let fiber = manual
        .fiber
        .unwrap_or((kcal * FIBER_PER_1000_KCAL / 1000.0).round());
    Some(Target {
        kcal,
        protein,
        carbs,
        fat,
        fiber,
    })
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
    };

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
        };
        let target = target(Some(&small), &Manual::default(), None).expect("a target");
        assert_eq!(target.kcal, 1200.0);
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
