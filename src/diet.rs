//! How well a meal suits a diet that spares the gallbladder: a rule of thumb
//! from fat and a few flags, not medical advice.

use serde::{Deserialize, Serialize};

use crate::nutrition::{Flag, Flags, tenths};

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
}

/// Judges a meal by the upper estimate of its fat. `eaten` is the fat of the
/// same day without this meal, also its upper estimate.
pub fn verdict(limits: &Limits, fat_high: f64, flags: &Flags, eaten: f64) -> Verdict {
    let fat = grams(fat_high);
    let meal = grams(limits.meal);
    let mut level = Level::Ok;
    let mut reasons = Vec::new();
    if fat_high > limits.meal {
        level = Level::Avoid;
        reasons.push(format!("až {fat} g tuku, limit na jídlo je {meal} g"));
    } else if fat_high > limits.meal * 2.0 / 3.0 {
        level = Level::Careful;
        reasons.push(format!("až {fat} g tuku z {meal} g na jídlo"));
    }
    if !flags.is_empty() {
        level = level.max(Level::Careful);
        let names: Vec<_> = flags.iter().map(|flag| name(*flag)).collect();
        reasons.push(names.join(", "));
    }
    if eaten + fat_high > limits.day {
        level = level.max(Level::Careful);
        let day = grams(limits.day);
        reasons.push(format!("překročí denní limit {day} g tuku"));
    }
    if reasons.is_empty() {
        reasons.push(format!("nejvýš {fat} g tuku"));
    }
    Verdict {
        level,
        reason: sentence(&reasons.join("; ")),
    }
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

    fn level(fat_high: f64, flags: &[Flag], eaten: f64) -> Level {
        verdict(&LIMITS, fat_high, &flags.iter().copied().collect(), eaten).level
    }

    #[test]
    fn fat_of_the_meal_decides_first() {
        assert_eq!(level(10.0, &[], 0.0), Level::Ok);
        assert_eq!(level(10.1, &[], 0.0), Level::Careful);
        assert_eq!(level(15.0, &[], 0.0), Level::Careful);
        assert_eq!(level(15.1, &[], 0.0), Level::Avoid);
    }

    #[test]
    fn flags_and_the_day_only_warn() {
        assert_eq!(level(1.0, &[Flag::Alcohol], 0.0), Level::Careful);
        assert_eq!(level(5.0, &[], 45.0), Level::Ok);
        assert_eq!(level(5.1, &[], 45.0), Level::Careful);
        assert_eq!(level(16.0, &[Flag::Fried], 45.0), Level::Avoid);
    }

    #[test]
    fn says_why_in_one_sentence() {
        let flags = Flags::from([Flag::Fried, Flag::Cream]);
        assert_eq!(
            verdict(&LIMITS, 22.5, &flags, 40.0).reason,
            "Až 22,5 g tuku, limit na jídlo je 15 g; smažené, smetana; \
             překročí denní limit 50 g tuku."
        );
        assert_eq!(
            verdict(&LIMITS, 4.0, &Flags::new(), 0.0).reason,
            "Nejvýš 4 g tuku."
        );
    }
}
