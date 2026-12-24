//! What a user tells about themselves and which targets follow from it.

use jiff::civil::Date;
use serde::{Deserialize, Serialize};

use crate::diet::Limits;
use crate::error::AppError;
use crate::target::{
    self, Activity, Body, Energy, Goal, Manual, Pace, Sex, Target, lowest_energy,
    lowest_healthy_weight,
};
use crate::text::decimal;

const MAX_WEIGHT_KG: f64 = 400.0;
const MAX_ADJUSTMENT: f64 = 1000.0;
const MAX_AGE: i16 = 120;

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
    /// How much more energy is needed than computed, as weeks of the diary
    /// and of weights showed.
    pub adjustment_kcal: f64,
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
                within(Some(self.adjustment_kcal), -MAX_ADJUSTMENT, MAX_ADJUSTMENT),
                "Úprava energie může být nejvýš 1000 kcal na obě strany.",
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

    /// What depends on the present and on the profile `old` that this one
    /// replaces: values from an older version of the app may stay.
    pub fn check_change(
        &self,
        old: &Self,
        weight_kg: Option<f64>,
        today: Date,
    ) -> Result<(), AppError> {
        let ages = today.year() - MAX_AGE..=today.year();
        let born = self
            .birth_year
            .filter(|_| self.birth_year != old.birth_year);
        if born.is_some_and(|year| !ages.contains(&year)) {
            return Err(AppError::invalid("Rok narození není v pořádku."));
        }
        let least = self.least_by_hand(weight_kg, today);
        let kept = (old.goal, old.manual.kcal) == (self.goal, self.manual.kcal);
        let low = self.manual.kcal.is_some_and(|kcal| kcal < least);
        if low && !kept && self.goal == Some(Goal::Lose) {
            return Err(AppError::invalid(format!(
                "Tak málo energie by ti nedělalo dobře. Při hubnutí nastav aspoň {} kcal na den.",
                decimal(least)
            )));
        }
        Ok(())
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
            self.least_by_hand(weight_kg, day),
            self.limits().map(|limits| limits.day),
        )
    }

    /// Energy that keeps the weight.
    pub fn need(&self, weight_kg: Option<f64>, day: Date) -> Option<f64> {
        self.body(weight_kg, day).map(|body| body.need())
    }

    /// Without the whole profile only what holds for everybody.
    fn least_by_hand(&self, weight_kg: Option<f64>, day: Date) -> f64 {
        let body = self.body(weight_kg, day);
        body.map_or_else(|| lowest_energy(self.sex), |body| body.least_by_hand())
    }

    /// Tells the energy for the goal from a real need. `None` when something
    /// is not filled in.
    pub fn energy(&self, weight_kg: Option<f64>, day: Date) -> Option<impl Fn(f64) -> Energy> {
        let body = self.body(weight_kg, day)?;
        Some(move |need| body.energy(need))
    }

    /// Makes `kcal` the target. One that is set by hand stays set by hand.
    pub fn set_energy(&mut self, weight_kg: Option<f64>, day: Date, kcal: f64) {
        if self.manual.kcal.is_some() {
            self.manual.kcal = Some(kcal);
        } else if let Some(body) = self.body(weight_kg, day) {
            let adjustment = body.adjustment_for(kcal).round();
            self.adjustment_kcal = adjustment.clamp(-MAX_ADJUSTMENT, MAX_ADJUSTMENT);
        }
    }

    /// The profile that replaces `old`: what was learned with another activity
    /// does not hold any more.
    pub fn instead_of(&self, old: &Self) -> Self {
        let learned = self.adjustment_kcal == old.adjustment_kcal;
        let adjustment_kcal = if learned && self.activity != old.activity {
            0.0
        } else {
            self.adjustment_kcal
        };
        Self {
            adjustment_kcal,
            ..self.clone()
        }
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
            target_weight_kg: self.target_weight_kg,
            adjustment: self.adjustment_kcal,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TODAY: Date = Date::constant(2026, 3, 8);

    fn profile(goal: Goal, kcal: f64, birth_year: i16) -> Profile {
        Profile {
            goal: Some(goal),
            birth_year: Some(birth_year),
            manual: Manual {
                kcal: Some(kcal),
                ..Manual::default()
            },
            ..Profile::default()
        }
    }

    #[test]
    fn what_an_older_version_stored_stays() {
        let old = profile(Goal::Lose, 900.0, 2030);
        let change = |new: &Profile| new.check_change(&old, None, TODAY);
        let kept = Profile {
            height_cm: Some(170.0),
            ..old.clone()
        };
        assert!(change(&kept).is_ok());
        let warned = kept.target(None, TODAY).expect("a target");
        assert_eq!(warned.bounds.kcal, Some(target::Bound::UnderMinimum));
        assert!(change(&profile(Goal::Lose, 1000.0, 2030)).is_err());
        assert!(change(&profile(Goal::Lose, 1200.0, 2030)).is_ok());
        assert!(change(&profile(Goal::Keep, 900.0, 2030)).is_ok());
        assert!(change(&profile(Goal::Lose, 900.0, 2027)).is_err());
        assert!(change(&profile(Goal::Lose, 900.0, 1905)).is_err());
        assert!(change(&profile(Goal::Lose, 900.0, 1906)).is_ok());
    }
}
