//! What a user tells about themselves and which targets follow from it.

use jiff::civil::Date;
use serde::{Deserialize, Serialize};

use crate::diet::Limits;
use crate::error::AppError;
use crate::target::{
    self, Activity, Body, Bound, ByHand, Goal, Manual, Pace, Range, Sex, Target,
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
    /// The weight that is being kept. It is no choice of the user and is not a
    /// part of what they send or what is stored with the rest.
    #[serde(skip)]
    pub kept_weight_kg: Option<f64>,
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

/// The present weight, in kg.
#[derive(Debug, Clone, Copy)]
pub struct Weighed {
    pub trend: f64,
    /// What the scales showed last.
    pub last: f64,
}

/// A value that can be set by hand and why a very odd one is refused.
struct HandValue {
    of: fn(&Manual) -> Option<f64>,
    range: fn(&ByHand) -> Range,
    unit: &'static str,
    too_little: &'static str,
    too_much: &'static str,
}

const HAND_VALUES: [HandValue; 5] = [
    HandValue {
        of: |manual| manual.kcal,
        range: |ranges| ranges.kcal,
        unit: "kcal",
        too_little: "Tak málo energie by ti nedělalo dobře.",
        too_much: "Tolik energie by ti nedělalo dobře.",
    },
    HandValue {
        of: |manual| manual.protein,
        range: |ranges| ranges.protein,
        unit: "g",
        too_little: "Tak málo bílkovin by ti nedělalo dobře, tělo by si je bralo ze svalů.",
        too_much: "Tolik bílkovin tělo nevyužije.",
    },
    HandValue {
        of: |manual| manual.carbs,
        range: |ranges| ranges.carbs,
        unit: "g",
        too_little: "Tak málo sacharidů by ti nedělalo dobře, mozek a svaly z nich berou sílu.",
        too_much: "Tolik sacharidů tělo nevyužije.",
    },
    HandValue {
        of: |manual| manual.fat,
        range: |ranges| ranges.fat,
        unit: "g",
        too_little: "Tak málo tuku by ti nedělalo dobře, tělo ho potřebuje třeba kvůli vitaminům.",
        too_much: "Tolik tuku by ti nedělalo dobře.",
    },
    HandValue {
        of: |manual| manual.fiber,
        range: |ranges| ranges.fiber,
        unit: "g",
        too_little: "Tak málo vlákniny by ti nedělalo dobře, potřebuje ji trávení.",
        too_much: "Tolik vlákniny by trávení nezvládlo.",
    },
];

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
    /// replaces: values from an older version of the app may stay. `weight_kg`
    /// is what the targets follow from, however old, `lately` what the user
    /// weighs now.
    pub fn check_change(
        &self,
        old: &Self,
        weight_kg: Option<f64>,
        lately: Option<Weighed>,
        today: Date,
    ) -> Result<(), AppError> {
        let ages = today.year() - MAX_AGE..=today.year();
        let born = self
            .birth_year
            .filter(|_| self.birth_year != old.birth_year);
        if born.is_some_and(|year| !ages.contains(&year)) {
            return Err(AppError::invalid("Rok narození není v pořádku."));
        }
        if (old.goal, old.target_weight_kg) != (self.goal, self.target_weight_kg)
            && let Some(weight) = lately
        {
            self.check_direction(weight)?;
        }
        if old.goal != self.goal && self.goal == Some(Goal::Lose) && !self.may_lose(lately) {
            return Err(AppError::invalid(
                "Váha je na spodní hranici zdravého rozmezí nebo pod ní, hubnout by ti teď \
                 nedělalo dobře. Zvol raději držet váhu nebo přibrat.",
            ));
        }
        self.check_by_hand(old, weight_kg, today)
    }

    /// May losing weight be a new goal? Not for who weighs no more than what is
    /// just healthy.
    pub fn may_lose(&self, lately: Option<Weighed>) -> bool {
        !self
            .height_cm
            .zip(lately)
            .is_some_and(|(height, weight)| weight.trend <= lowest_healthy_weight(height))
    }

    /// The target weight is where the goal leads to. The trend may be a little
    /// behind the scales, so it has to be wrong by both.
    fn check_direction(&self, weight: Weighed) -> Result<(), AppError> {
        let Some((target, goal)) = self.target_weight_kg.zip(self.goal) else {
            return Ok(());
        };
        let Weighed { trend, last } = weight;
        let too_thin = self
            .height_cm
            .is_some_and(|height| last <= lowest_healthy_weight(height));
        let (is, instead) = match goal {
            Goal::Lose if target > trend.max(last) && too_thin => (
                "vyšší",
                "Hubnout by ti teď nedělalo dobře, zvol raději držet váhu nebo přibrat.",
            ),
            Goal::Lose if target > trend.max(last) => (
                "vyšší",
                "Na hubnutí zvol nižší, nebo si nastav, že chceš přibrat.",
            ),
            Goal::Gain if target < trend.min(last) => (
                "nižší",
                "Na přibírání zvol vyšší, nebo si nastav, že chceš zhubnout.",
            ),
            Goal::Lose | Goal::Keep | Goal::Gain => return Ok(()),
        };
        Err(AppError::invalid(format!(
            "Cílová váha je {is} než současná, ta je {} kg. {instead}",
            decimal(last)
        )))
    }

    /// Too little is refused only when losing: another goal may have a reason
    /// that a doctor knows. Too much is good for nobody.
    fn check_by_hand(
        &self,
        old: &Self,
        weight_kg: Option<f64>,
        today: Date,
    ) -> Result<(), AppError> {
        let ranges = self.by_hand(weight_kg, today);
        for value in HAND_VALUES {
            let new = (value.of)(&self.manual);
            let Some(set) = new.filter(|_| (old.goal, (value.of)(&old.manual)) != (self.goal, new))
            else {
                continue;
            };
            let range = (value.range)(&ranges);
            match range.bound(set) {
                Some(Bound::UnderMinimum) if self.goal == Some(Goal::Lose) => {
                    return Err(AppError::invalid(format!(
                        "{} Při hubnutí nastav aspoň {} {} na den.",
                        value.too_little,
                        decimal(range.least),
                        value.unit
                    )));
                }
                Some(Bound::OverMaximum) => {
                    return Err(AppError::invalid(format!(
                        "{} Nastav nejvýš {} {} na den.",
                        value.too_much,
                        decimal(range.most),
                        value.unit
                    )));
                }
                _ => {}
            }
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
            &self.by_hand(weight_kg, day),
            self.fat_limit(),
        )
    }

    /// Energy that keeps the weight of most people like this one, whatever
    /// was learned from the diary.
    pub fn usual_need(&self, weight_kg: Option<f64>, day: Date) -> Option<f64> {
        self.body(weight_kg, day).map(|body| body.usual_need())
    }

    fn by_hand(&self, weight_kg: Option<f64>, day: Date) -> ByHand {
        let body = self.body(weight_kg, day);
        ByHand::new(body.as_ref(), self.sex, self.fat_limit())
    }

    /// Of the diet, for a day.
    fn fat_limit(&self) -> Option<f64> {
        self.limits().map(|limits| limits.day)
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

    /// The same with the goal to keep the weight of `kg`.
    pub fn keeping(&self, kg: f64) -> Self {
        Self {
            goal: Some(Goal::Keep),
            kept_weight_kg: Some(kg),
            ..self.clone()
        }
    }

    /// `None` when the year of birth is not filled in.
    fn age(&self, day: Date) -> Option<f64> {
        Some(f64::from(day.year() - self.birth_year?).max(0.0))
    }

    /// Is it known to be one?
    pub fn is_minor(&self, day: Date) -> bool {
        self.age(day).is_some_and(target::is_minor)
    }

    /// What to compare the waist with, `None` when that would tell nothing.
    pub fn height_for_waist(&self, weight_kg: Option<f64>, day: Date) -> Option<f64> {
        let (height, age, weight) = (self.height_cm?, self.age(day)?, weight_kg?);
        target::waist_tells(age, height, weight).then_some(height)
    }

    /// `None` when something is not filled in.
    pub fn body(&self, weight_kg: Option<f64>, day: Date) -> Option<Body> {
        Some(Body {
            sex: self.sex?,
            age: self.age(day)?,
            height_cm: self.height_cm?,
            weight_kg: weight_kg?,
            activity: self.activity?,
            goal: self.goal?,
            pace: self.pace,
            target_weight_kg: self.target_weight_kg,
            adjustment: self.adjustment_kcal,
            kept_weight_kg: self.kept_weight_kg,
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
        let change = |new: &Profile| new.check_change(&old, None, None, TODAY);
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
