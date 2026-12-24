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

/// What a verdict is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Cause {
    /// The limit of a meal.
    Meal,
    /// What is left of the day.
    Day,
    Flags,
    UnknownFlags,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Verdict {
    pub level: Level,
    /// A short Czech sentence.
    pub reason: String,
    /// In the order of the sentence, empty when nothing is wrong.
    pub causes: Vec<Cause>,
    /// How much of the portion fits the limits: `None` for all of it, zero
    /// when not even a quarter does. Thirds are rounded.
    pub portion: Option<f64>,
}

/// Parts of a portion that people can put on a plate: numerator, denominator
/// and the number that is shown.
const PARTS: [(i64, i64, f64); 5] = [
    (3, 4, 0.75),
    (2, 3, 0.67),
    (1, 2, 0.5),
    (1, 3, 0.33),
    (1, 4, 0.25),
];

impl Limits {
    /// What may still be eaten on a day, never below zero.
    pub fn left(&self, eaten: f64) -> f64 {
        tenths((self.day - eaten).max(0.0))
    }
}

/// For comparing: whole numbers have exact thirds and exact sums.
fn hundredths(grams: f64) -> i64 {
    (grams * 100.0).round() as i64
}

/// What speaks against a meal, piece by piece.
struct Findings {
    level: Level,
    causes: Vec<Cause>,
    reasons: Vec<String>,
}

impl Findings {
    /// Too much fat for a meal is what is likely, the upper estimate warns.
    fn of_fat(limits: &Limits, meal: &Values) -> Self {
        let mut findings = Self {
            level: Level::Ok,
            causes: Vec::new(),
            reasons: Vec::new(),
        };
        let limit = grams(limits.meal);
        let (likely, high) = (grams(meal.fat), grams(meal.fat_high));
        let most = hundredths(limits.meal);
        let (level, reason) = if hundredths(meal.fat) > most {
            let reason = format!("asi {likely} g tuku, limit na jídlo je {limit} g");
            (Level::Avoid, reason)
        } else if hundredths(meal.fat_high) > most {
            let reason = format!("až {high} g tuku, limit na jídlo je {limit} g");
            (Level::Careful, reason)
        } else if hundredths(meal.fat_high) * 3 > most * 2 {
            (
                Level::Careful,
                format!("až {high} g tuku z {limit} g na jídlo"),
            )
        } else {
            return findings;
        };
        findings.add(level, Cause::Meal, reason);
        findings
    }

    fn add(&mut self, level: Level, cause: Cause, reason: String) {
        self.level = self.level.max(level);
        self.causes.push(cause);
        self.reasons.push(reason);
    }

    /// `room` is the most fat that would be fine, in hundredths.
    fn verdict(mut self, meal: &Values, room: i64) -> Verdict {
        if self.reasons.is_empty() {
            let high = grams(meal.fat_high);
            self.reasons.push(format!("nejvýš {high} g tuku"));
        }
        Verdict {
            level: self.level,
            reason: sentence(&self.reasons.join("; ")),
            causes: self.causes,
            portion: portion(hundredths(meal.fat_high), room),
        }
    }
}

/// Judges a meal: by its fat, by what is left of the day and by flags, `None`
/// when nobody looked for them. `eaten` is the fat of the same day without
/// this meal, its upper estimate.
pub fn verdict(limits: &Limits, meal: &Values, flags: Option<&Flags>, eaten: f64) -> Verdict {
    let mut findings = Findings::of_fat(limits, meal);
    match flags {
        None => findings.add(
            Level::Careful,
            Cause::UnknownFlags,
            "neví se, jestli je smažené, tučné nebo ostré".to_owned(),
        ),
        Some(flags) if !flags.is_empty() => {
            let names: Vec<_> = flags.iter().map(|flag| name(*flag)).collect();
            findings.add(Level::Careful, Cause::Flags, names.join(", "));
        }
        Some(_) => {}
    }
    let left = hundredths(limits.day - eaten).max(0);
    if hundredths(meal.fat_high) > left {
        let day = grams(limits.day);
        let reason = format!("překročí denní limit {day} g tuku");
        findings.add(Level::Careful, Cause::Day, reason);
    }
    findings.verdict(meal, hundredths(limits.meal).min(left))
}

/// Judges all that was eaten at one meal only by the limit of a meal.
pub fn verdict_on_fat(limits: &Limits, meal: &Values) -> Verdict {
    Findings::of_fat(limits, meal).verdict(meal, hundredths(limits.meal))
}

fn portion(fat: i64, room: i64) -> Option<f64> {
    if fat <= room {
        return None;
    }
    let part = PARTS
        .into_iter()
        .find(|(part, whole, _)| fat * part <= room * whole);
    Some(part.map_or(0.0, |(_, _, shown)| shown))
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
            // Exactly two thirds and one third.
            (22.5, 0.0, Some(0.67)),
            (22.6, 0.0, Some(0.5)),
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
            // 0.3 g and 0.1 g, which have no exact sums in binary.
            (0.3, 49.7, None),
            (0.3, 49.9, Some(0.33)),
        ] {
            let verdict = judge(1.0, fat_high, Some(&[]), eaten);
            assert_eq!(verdict.portion, expected, "{fat_high} after {eaten}");
        }
    }

    #[test]
    fn names_the_causes_in_the_order_of_the_sentence() {
        for (verdict, expected) in [
            (judge(3.0, 4.0, Some(&[]), 0.0), &[][..]),
            (judge(3.0, 10.1, Some(&[]), 0.0), &[Cause::Meal]),
            (
                judge(3.0, 4.0, None, 48.0),
                &[Cause::UnknownFlags, Cause::Day],
            ),
            (
                judge(16.0, 20.0, Some(&[Flag::Fried]), 48.0),
                &[Cause::Meal, Cause::Flags, Cause::Day],
            ),
        ] {
            assert_eq!(verdict.causes, expected, "{}", verdict.reason);
        }
    }

    #[test]
    fn a_whole_meal_is_judged_only_by_its_fat() {
        let values = Values {
            fat: 12.0,
            fat_high: 20.0,
            ..Values::default()
        };
        let verdict = verdict_on_fat(&LIMITS, &values);
        assert_eq!(verdict.level, Level::Careful);
        assert_eq!(verdict.causes, [Cause::Meal]);
        assert_eq!(verdict.portion, Some(0.75));
        let little = verdict_on_fat(&LIMITS, &Values::default());
        assert_eq!((little.level, little.causes), (Level::Ok, Vec::new()));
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
