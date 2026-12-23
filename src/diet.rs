//! How well a meal suits a diet that spares the gallbladder: a rule of thumb
//! from fat and a few flags, not medical advice.

use serde::{Deserialize, Serialize};

use crate::nutrition::{Flag, Flags, Values, tenths};

/// Most fat in grams.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Limits {
    pub meal: f64,
    pub day: f64,
}

impl Default for Limits {
    /// A usual orientation; everybody should set theirs with a doctor.
    fn default() -> Self {
        Self {
            meal: 15.0,
            day: 50.0,
        }
    }
}

/// From the best to the worst.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    Ok,
    Careful,
    Avoid,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Verdict {
    pub level: Level,
    /// A short Czech sentence.
    pub reason: String,
    /// How much of the portion fits the limits: `None` for all of it, zero
    /// when not even a quarter does.
    pub portion: Option<f64>,
}

/// Parts of a portion that people can put on a plate.
const PARTS: [f64; 5] = [0.75, 0.67, 0.5, 0.33, 0.25];

impl Limits {
    /// What may still be eaten on a day, never below zero.
    pub fn left(&self, eaten: f64) -> f64 {
        tenths((self.day - eaten).max(0.0))
    }
}

/// Judges a meal: too much fat is what is likely, a warning comes also from
/// the upper estimate and from flags, `None` when nobody looked for them.
/// `eaten` is the fat of the same day without this meal, its upper estimate.
pub fn verdict(limits: &Limits, meal: &Values, flags: Option<&Flags>, eaten: f64) -> Verdict {
    let left = limits.left(eaten);
    let high = grams(meal.fat_high);
    let limit = grams(limits.meal);
    let mut level = Level::Ok;
    let mut reasons = Vec::new();
    if meal.fat > limits.meal {
        level = Level::Avoid;
        let fat = grams(meal.fat);
        reasons.push(format!("asi {fat} g tuku, limit na jídlo je {limit} g"));
    } else if meal.fat_high > limits.meal {
        level = Level::Careful;
        reasons.push(format!("až {high} g tuku, limit na jídlo je {limit} g"));
    } else if meal.fat_high > limits.meal * 2.0 / 3.0 {
        level = Level::Careful;
        reasons.push(format!("až {high} g tuku z {limit} g na jídlo"));
    }
    match flags {
        None => {
            level = level.max(Level::Careful);
            reasons.push("neví se, jestli je smažené, tučné nebo ostré".to_owned());
        }
        Some(flags) if !flags.is_empty() => {
            level = level.max(Level::Careful);
            let names: Vec<_> = flags.iter().map(|flag| name(*flag)).collect();
            reasons.push(names.join(", "));
        }
        Some(_) => {}
    }
    if meal.fat_high > left {
        level = level.max(Level::Careful);
        let day = grams(limits.day);
        reasons.push(format!("překročí denní limit {day} g tuku"));
    }
    if reasons.is_empty() {
        reasons.push(format!("nejvýš {high} g tuku"));
    }
    Verdict {
        level,
        reason: sentence(&reasons.join("; ")),
        portion: portion(meal.fat_high, limits.meal.min(left)),
    }
}

fn portion(fat: f64, room: f64) -> Option<f64> {
    if fat <= room {
        return None;
    }
    let part = PARTS.into_iter().find(|part| fat * part <= room);
    Some(part.unwrap_or(0.0))
}

fn name(flag: Flag) -> &'static str {
    match flag {
        Flag::Fried => "smažené",
        Flag::FattyMeat => "tučné maso",
        Flag::Cream => "smetana",
        Flag::Alcohol => "alkohol",
        Flag::Spicy => "ostré",
        Flag::Bloating => "nadýmavé",
    }
}

/// With a decimal comma and without a useless zero.
fn grams(value: f64) -> String {
    tenths(value).to_string().replace('.', ",")
}

fn sentence(text: &str) -> String {
    let mut letters = text.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).chain(['.']).collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIMITS: Limits = Limits {
        meal: 15.0,
        day: 50.0,
    };

    fn judge(fat: f64, fat_high: f64, flags: Option<&[Flag]>, eaten: f64) -> Verdict {
        let values = Values {
            fat,
            fat_high,
            ..Values::default()
        };
        let flags = flags.map(|flags| flags.iter().copied().collect::<Flags>());
        verdict(&LIMITS, &values, flags.as_ref(), eaten)
    }

    fn level(fat: f64, fat_high: f64, flags: &[Flag], eaten: f64) -> Level {
        judge(fat, fat_high, Some(flags), eaten).level
    }

    #[test]
    fn likely_fat_forbids_and_the_upper_estimate_warns() {
        assert_eq!(level(4.0, 10.0, &[], 0.0), Level::Ok);
        assert_eq!(level(4.0, 10.1, &[], 0.0), Level::Careful);
        assert_eq!(level(15.0, 40.0, &[], 0.0), Level::Careful);
        assert_eq!(level(15.1, 15.1, &[], 0.0), Level::Avoid);
    }

    #[test]
    fn flags_and_the_day_only_warn() {
        assert_eq!(level(1.0, 1.0, &[Flag::Alcohol], 0.0), Level::Careful);
        assert_eq!(level(5.0, 5.0, &[], 45.0), Level::Ok);
        assert_eq!(level(5.0, 5.1, &[], 45.0), Level::Careful);
        assert_eq!(level(16.0, 16.0, &[Flag::Fried], 45.0), Level::Avoid);
        // Nothing gets worse by food without fat.
        assert_eq!(level(0.0, 0.0, &[], 60.0), Level::Ok);
    }

    #[test]
    fn unknown_flags_are_never_fine() {
        let verdict = judge(1.0, 1.0, None, 0.0);
        assert_eq!(verdict.level, Level::Careful);
        assert_eq!(
            verdict.reason,
            "Neví se, jestli je smažené, tučné nebo ostré."
        );
        assert_eq!(judge(20.0, 25.0, None, 0.0).level, Level::Avoid);
    }

    #[test]
    fn says_which_part_fits_the_meal_and_the_day() {
        for (fat_high, eaten, expected) in [
            (15.0, 0.0, None),
            (20.0, 0.0, Some(0.75)),
            (22.0, 0.0, Some(0.67)),
            (30.0, 0.0, Some(0.5)),
            (45.0, 0.0, Some(0.33)),
            (60.0, 0.0, Some(0.25)),
            (60.1, 0.0, Some(0.0)),
            // 5 g are left today.
            (5.0, 45.0, None),
            (10.0, 45.0, Some(0.5)),
            (10.0, 50.0, Some(0.0)),
            (10.0, 70.0, Some(0.0)),
            (0.0, 70.0, None),
        ] {
            let verdict = judge(1.0, fat_high, Some(&[]), eaten);
            assert_eq!(verdict.portion, expected, "{fat_high} after {eaten}");
        }
    }

    #[test]
    fn says_why_in_one_sentence() {
        assert_eq!(
            judge(17.0, 22.5, Some(&[Flag::Fried, Flag::Cream]), 40.0).reason,
            "Asi 17 g tuku, limit na jídlo je 15 g; smažené, smetana; \
             překročí denní limit 50 g tuku."
        );
        assert_eq!(
            judge(12.0, 22.5, Some(&[]), 0.0).reason,
            "Až 22,5 g tuku, limit na jídlo je 15 g."
        );
        assert_eq!(judge(3.0, 4.0, Some(&[]), 0.0).reason, "Nejvýš 4 g tuku.");
    }
}
