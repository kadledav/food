//! What a user tells about themselves and which targets follow from it.

use jiff::civil::Date;
use serde::{Deserialize, Serialize};

use crate::diet::Limits;
use crate::error::AppError;
use crate::target::{self, Activity, Body, Goal, Manual, Pace, Sex, Target, lowest_healthy_weight};
use crate::text::decimal;

const MAX_WEIGHT_KG: f64 = 400.0;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub height_cm: Option<f64>,
    pub birth_year: Option<i16>,
    pub sex: Option<Sex>,
    pub activity: Option<Activity>,
    pub goal: Option<Goal>,
    pub pace: Pace,
    pub target_weight_kg: Option<f64>,
    /// Targets set by hand.
    pub manual: Manual,
    /// From the wrist to the tip of the middle finger, a scale for photos.
    pub hand_cm: Option<f64>,
    pub diet: Diet,
}

/// The diet that spares the gallbladder.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Diet {
    pub enabled: bool,
    pub limits: Limits,
}

impl Profile {
    pub fn check(&self) -> Result<(), AppError> {
        let within = |value: Option<f64>, min: f64, max: f64| {
            value.is_none_or(|value| (min..=max).contains(&value))
        };
        let year = self.birth_year.map(f64::from);
        let manual = &self.manual;
        let limits = &self.diet.limits;
        for (valid, message) in [
            (
                within(self.height_cm, 100.0, 250.0),
                "Výška musí být 100 až 250 cm.",
            ),
            (within(year, 1900.0, 2100.0), "Rok narození není v pořádku."),
            (
                within(self.hand_cm, 10.0, 30.0),
                "Délka ruky musí být 10 až 30 cm.",
            ),
            (
                within(manual.kcal, 500.0, 10_000.0),
                "Energie musí být 500 až 10000 kcal.",
            ),
            (
                [manual.protein, manual.carbs, manual.fat, manual.fiber]
                    .iter()
                    .all(|grams| within(*grams, 0.0, 2000.0)),
                "Cíle v gramech musí být 0 až 2000.",
            ),
            (
                within(Some(limits.meal), 1.0, 200.0) && within(Some(limits.day), 1.0, 500.0),
                "Limit tuku musí být 1 až 200 g na jídlo a 1 až 500 g na den.",
            ),
            (
                limits.meal <= limits.day,
                "Limit na jídlo nesmí být vyšší než na den.",
            ),
        ] {
            if !valid {
                return Err(AppError::invalid(message));
            }
        }
        self.check_target_weight()
    }

    fn check_target_weight(&self) -> Result<(), AppError> {
        let Some(kg) = self.target_weight_kg else {
            return Ok(());
        };
        let height = self.height_cm.ok_or_else(|| {
            AppError::invalid("K cílové váze doplň výšku, podle ní se pozná, jaká váha je zdravá.")
        })?;
        let least = lowest_healthy_weight(height);
        if kg < least {
            return Err(AppError::invalid(format!(
                "Tak nízká váha by ti už nedělala dobře. Při výšce {} cm zvol aspoň {} kg.",
                decimal(height),
                decimal(least)
            )));
        }
        if kg > MAX_WEIGHT_KG {
            return Err(AppError::invalid(format!(
                "Cílová váha může být nejvýš {MAX_WEIGHT_KG} kg."
            )));
        }
        Ok(())
    }

    /// The limits when the diet is on.
    pub fn limits(&self) -> Option<Limits> {
        self.diet.enabled.then_some(self.diet.limits)
    }

    pub fn target(&self, weight_kg: Option<f64>, day: Date) -> Option<Target> {
        let body = self.body(weight_kg, day);
        target::target(
            body.as_ref(),
            &self.manual,
            self.limits().map(|limits| limits.day),
        )
    }

    fn body(&self, weight_kg: Option<f64>, day: Date) -> Option<Body> {
        Some(Body {
            sex: self.sex?,
            age: f64::from(day.year() - self.birth_year?).max(0.0),
            height_cm: self.height_cm?,
            weight_kg: weight_kg?,
            activity: self.activity?,
            goal: self.goal?,
            pace: self.pace,
        })
    }
}
