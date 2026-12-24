//! How well a meal suits a diet that spares the gallbladder: a rule of thumb
//! from fat and a few flags, not medical advice.

use serde::{Deserialize, Serialize};

use crate::meal::Meal;
use crate::nutrition::{Flag, Flags, Values, tenths};
use crate::text::decimal;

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
    /// The same, but only together with what was eaten at that meal before.
    MealSoFar,
    /// What is left of the day.
    Day,
    Flags,
    UnknownFlags,
    /// Something in it has values that nobody knows.
    Incomplete,
    /// Values that somebody may have typed in wrongly.
    Doubt,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Verdict {
    pub level: Level,
    /// A short Czech sentence.
    pub reason: String,
    /// In the order of the sentence, empty when nothing is wrong.
    pub causes: Vec<Cause>,
    /// How much of the portion fits the limits: `None` for all of it, zero
    /// when not even a quarter does. Thirds are rounded.
    pub portion: Option<f64>,
    /// `None` when it was the first at its meal.
    pub meal_so_far: Option<MealSoFar>,
    /// Is it over the limit of a meal without anything else, by the upper
    /// estimate?
    pub too_fat: bool,
    /// Only when its meal was over the limit before it and it is not to blame.
    pub alone: Option<Alone>,
}

/// What is said of food once it was eaten, when nothing can be advised any more.
/// The diary, the answer after eating and the notifications all say this.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Said {
    Fine,
    /// The meal was over the limit already without it.
    FineAlone,
    TooFat,
    /// By its fat on the edge.
    Edge,
    /// The fat fits, only nobody knows how it was made.
    Fits,
    /// For what is in it, not for the fat.
    Ungentle,
    Unsure,
}

/// As the page gets it.
#[derive(Serialize)]
struct Shown<'a> {
    level: Level,
    reason: &'a str,
    causes: &'a [Cause],
    portion: Option<f64>,
    meal_so_far: Option<MealSoFar>,
    too_fat: bool,
    alone: Option<&'a Alone>,
    said: Said,
}

impl Serialize for Verdict {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        Shown {
            level: self.level,
            reason: &self.reason,
            causes: &self.causes,
            portion: self.portion,
            meal_so_far: self.meal_so_far,
            too_fat: self.too_fat,
            alone: self.alone.as_ref(),
            said: self.said(),
        }
        .serialize(serializer)
    }
}

/// Food judged by itself, as if nothing had been eaten before it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Alone {
    pub level: Level,
    pub reason: String,
    pub causes: Vec<Cause>,
}

/// Said of food with something in it that nobody knows the values of.
const INCOMPLETE: &str = "Hodnoty nejsou úplné, tuku může být víc.";

impl Verdict {
    /// Food is not to blame for what was eaten before it.
    pub fn said(&self) -> Said {
        let (level, causes) = match &self.alone {
            Some(alone) => (alone.level, &alone.causes),
            None => (self.level, &self.causes),
        };
        let has = |cause| causes.contains(&cause);
        match level {
            Level::Ok if self.alone.is_some() => Said::FineAlone,
            Level::Ok => Said::Fine,
            Level::Avoid => Said::TooFat,
            // That it fits is not true once the meal is over the limit.
            Level::Careful if self.is_only_asking() && self.alone.is_none() => Said::Fits,
            Level::Careful if has(Cause::Meal) || has(Cause::MealSoFar) || has(Cause::Day) => {
                Said::Edge
            }
            Level::Careful if has(Cause::Flags) => Said::Ungentle,
            Level::Careful => Said::Unsure,
        }
    }

    /// Nothing speaks against the food, only nobody knows how it was made.
    pub fn is_only_asking(&self) -> bool {
        self.causes == [Cause::UnknownFlags]
    }

    /// The same about food of which a part is unknown: never that it is fine.
    pub fn incomplete(mut self) -> Self {
        self.level = self.level.max(Level::Careful);
        self.reason = if self.causes.is_empty() {
            // "At most so much fat" would not be true.
            INCOMPLETE.to_owned()
        } else {
            format!("{} {INCOMPLETE}", self.reason)
        };
        self.causes.push(Cause::Incomplete);
        self.alone = None;
        self
    }

    /// The same about values that may be wrong: never that it is fine. Why
    /// they may be is for the doubts themselves to say, not for `reason`.
    pub fn doubted(mut self) -> Self {
        self.level = self.level.max(Level::Careful);
        self.causes.push(Cause::Doubt);
        self.alone = None;
        self
    }
}

/// Fat of what was already eaten at the same meal of the day: soup before the
/// main course.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct MealSoFar {
    pub meal: Meal,
    fat: f64,
    pub fat_high: f64,
    /// Entries whose fat nobody knows, or not all of it.
    pub missing: usize,
    /// Of these the ones with some fat known.
    #[serde(skip)]
    incomplete: usize,
    #[serde(skip)]
    entries: usize,
}

impl MealSoFar {
    pub fn nothing(meal: Meal) -> Self {
        Self {
            meal,
            fat: 0.0,
            fat_high: 0.0,
            missing: 0,
            incomplete: 0,
            entries: 0,
        }
    }

    /// Adds something eaten, `None` when nobody knows its values.
    pub fn add(&mut self, eaten: Option<&Values>) {
        self.entries += 1;
        match eaten {
            Some(values) => {
                self.fat = tenths(self.fat + values.fat);
                self.fat_high = tenths(self.fat_high + values.fat_high);
            }
            None => self.missing += 1,
        }
    }

    /// Of what was added last only a part is known.
    pub fn miss_a_part(&mut self) {
        self.missing += 1;
        self.incomplete += 1;
    }

    /// What is left of the limit of a meal, never below zero.
    pub fn left(&self, limits: &Limits) -> f64 {
        tenths((limits.meal - self.fat_high).max(0.0))
    }

    /// Judges all of it only by the limit of a meal, unless nobody knows any
    /// of its fat.
    pub fn verdict(&self, limits: &Limits) -> Option<Verdict> {
        let all = self.with(&Values::default());
        let judged =
            Findings::of_fat(limits, &all, None).verdict(limits, &all, hundredths(limits.meal));
        let judged = match self.incomplete {
            0 => judged,
            _ => judged.incomplete(),
        };
        let unknown = self.missing - self.incomplete;
        (unknown < self.entries).then_some(judged)
    }

    fn with(&self, meal: &Values) -> Values {
        Values {
            fat: self.fat + meal.fat,
            fat_high: self.fat_high + meal.fat_high,
            ..Values::default()
        }
    }
}

/// What was eaten before the food that is judged, or besides it.
#[derive(Debug, Clone, Copy)]
pub struct Before {
    /// Fat of the whole day by the upper estimates.
    pub day: f64,
    pub meal: MealSoFar,
}

impl Before {
    /// The most fat in hundredths that food with so much of it may have to fit
    /// both the meal and the day.
    fn room(&self, limits: &Limits, fat: i64) -> i64 {
        if fat <= hundredths(TRIFLE) {
            return hundredths(limits.meal);
        }
        self.left(limits)
    }

    /// What is left of both the meal and the day.
    fn left(&self, limits: &Limits) -> i64 {
        let rest = hundredths(limits.meal - self.meal.fat_high).max(0);
        rest.min(self.day_left(limits))
    }

    fn day_left(&self, limits: &Limits) -> i64 {
        hundredths(limits.day - self.day).max(0)
    }

    /// How much it is with `meal`, over the limit of the day. Not "today": the
    /// diary says it about any day.
    fn over_day(&self, limits: &Limits, meal: &Values) -> String {
        let with = match self.day > 0.0 {
            true => "s tím, co už ten den bylo, je to ",
            false => "",
        };
        let vague = if is_exact(meal) { "" } else { "až " };
        let all = decimal(tenths(self.day + meal.fat_high));
        let limit = decimal(limits.day);
        format!("{with}{vague}{all} g tuku, limit na den je {limit} g")
    }

    /// What may still be eaten at the present meal.
    pub fn now(&self, limits: &Limits) -> Now {
        Now {
            meal: self.meal.meal,
            left: tenths(self.left(limits) as f64 / 100.0),
        }
    }

    /// The limit that has nothing left, the one of the day before that of the
    /// meal.
    pub fn spent(&self, limits: &Limits) -> Option<Spent> {
        if self.day_left(limits) == 0 {
            Some(Spent::Day)
        } else {
            (self.left(limits) == 0).then_some(Spent::Meal)
        }
    }

    /// Was the meal over its limit without this food, and has the food made
    /// neither the meal nor the day worse than they were?
    fn is_over_without(&self, limits: &Limits, food: &Values) -> bool {
        let before = Fat::of(limits, &self.meal.with(&Values::default()));
        let is_same = Fat::of(limits, &self.meal.with(food)) == before;
        let is_day_over = hundredths(self.day) > hundredths(limits.day);
        let fits_day = hundredths(food.fat_high) <= self.day_left(limits);
        before.is_over() && (is_trifle(food) || is_same && (is_day_over || fits_day))
    }
}

/// The most fat, by the upper estimate, that fits both the present meal and
/// what is left of the day.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Now {
    meal: Meal,
    left: f64,
}

/// A limit with nothing left of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Spent {
    Day,
    Meal,
}

/// The largest whole amount, of at most `most`, of a food that fits all of it,
/// when `fat` says how much an amount has. `None` when even `most` does. With nothing left it
/// is zero, although a trifle is still not judged worse: nobody should be
/// invited to it.
pub fn largest(
    limits: &Limits,
    fat: impl Fn(f64) -> f64,
    before: &Before,
    most: f64,
) -> Option<f64> {
    if fat(most) > 0.0 && before.left(limits) == 0 {
        return Some(0.0);
    }
    let fits = |amount: &u32| {
        let fat = hundredths(fat(f64::from(*amount)));
        portion(fat, before.room(limits, fat)).is_none()
    };
    let most = most as u32;
    let amount = (1..=most).take_while(fits).last().unwrap_or(0);
    (amount < most).then_some(f64::from(amount))
}

/// Food with at most so much fat, by the upper estimate, is not worse for what
/// was eaten before it: "rather not" for an apple after a rich lunch helps
/// nobody and teaches to ignore verdicts. It still counts in all sums.
const TRIFLE: f64 = 1.0;

fn is_trifle(food: &Values) -> bool {
    hundredths(food.fat_high) <= hundredths(TRIFLE)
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

/// The fat of a meal against its limit, from the best to the worst.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Fat {
    Fine,
    /// The upper estimate is over two thirds of the limit.
    Near,
    /// The upper estimate is over the limit.
    MaybeOver,
    /// What is likely is over the limit.
    Over,
}

impl Fat {
    fn of(limits: &Limits, meal: &Values) -> Self {
        let most = hundredths(limits.meal);
        let high = hundredths(meal.fat_high);
        if hundredths(meal.fat) > most {
            Self::Over
        } else if high > most {
            Self::MaybeOver
        } else if high * 3 > most * 2 {
            Self::Near
        } else {
            Self::Fine
        }
    }

    /// By the upper estimate, as everywhere.
    fn is_over(self) -> bool {
        self >= Self::MaybeOver
    }

    /// What it says about `meal`, if anything is wrong.
    fn finding(self, limits: &Limits, meal: &Values) -> Option<(Level, String)> {
        let limit = decimal(limits.meal);
        let high = at_most(meal, "až ");
        match self {
            Self::Fine => None,
            Self::Near => Some((
                Level::Careful,
                format!("{high} g tuku z {limit} g na jídlo"),
            )),
            // The same words: how sure it is, the level says.
            Self::MaybeOver => Some((
                Level::Careful,
                format!("{high} g tuku, limit na jídlo je {limit} g"),
            )),
            Self::Over => Some((
                Level::Avoid,
                format!("{high} g tuku, limit na jídlo je {limit} g"),
            )),
        }
    }
}

/// Is the fat known, for example from a package? Then no word makes it vague.
fn is_exact(meal: &Values) -> bool {
    hundredths(meal.fat) == hundredths(meal.fat_high)
}

/// The upper estimate, after `word` when it is one.
pub fn at_most(meal: &Values, word: &str) -> String {
    let word = if is_exact(meal) { "" } else { word };
    format!("{word}{}", decimal(meal.fat_high))
}

/// What speaks against a meal, piece by piece.
struct Findings {
    level: Level,
    causes: Vec<Cause>,
    reasons: Vec<String>,
}

impl Findings {
    /// Too much fat for a meal is what is likely, the upper estimate warns.
    /// What was eaten at that meal before counts too.
    fn of_fat(limits: &Limits, meal: &Values, so_far: Option<&MealSoFar>) -> Self {
        let mut findings = Self {
            level: Level::Ok,
            causes: Vec::new(),
            reasons: Vec::new(),
        };
        let alone = Fat::of(limits, meal);
        let together = so_far.map(|so_far| {
            let all = so_far.with(meal);
            (Fat::of(limits, &all), all, so_far.meal)
        });
        if let Some((fat, all, meal)) = together.filter(|(fat, ..)| *fat > alone) {
            if let Some((level, reason)) = fat.finding(limits, &all) {
                let reason = format!("s tím, co už bylo {}, {reason}", meal.czech_for());
                findings.add(level, Cause::MealSoFar, reason);
            }
        } else if let Some((level, reason)) = alone.finding(limits, meal) {
            findings.add(level, Cause::Meal, reason);
        }
        findings
    }

    fn add(&mut self, level: Level, cause: Cause, reason: String) {
        self.level = self.level.max(level);
        self.causes.push(cause);
        self.reasons.push(reason);
    }

    /// `None`: nobody looked for them. It is said only when nothing else is: a
    /// number says more, and the page asks about the flags anyway.
    fn add_flags(&mut self, flags: Option<&Flags>) {
        match flags {
            None if self.reasons.is_empty() => self.add(
                Level::Careful,
                Cause::UnknownFlags,
                "zkontroluj, jestli to není smažené nebo ostré".to_owned(),
            ),
            None => {
                self.level = self.level.max(Level::Careful);
                self.causes.push(Cause::UnknownFlags);
            }
            Some(flags) if !flags.is_empty() => {
                let names: Vec<_> = flags.iter().map(|flag| name(*flag)).collect();
                self.add(Level::Careful, Cause::Flags, names.join(", "));
            }
            Some(_) => {}
        }
    }

    /// All of it about `meal`.
    fn alone(mut self, meal: &Values) -> Alone {
        if self.reasons.is_empty() {
            let high = at_most(meal, "nejvýš ");
            self.reasons.push(format!("{high} g tuku"));
        }
        Alone {
            level: self.level,
            reason: sentence(&self.reasons.join("; ")),
            causes: self.causes,
        }
    }

    /// `room` is the most fat that would be fine, in hundredths.
    fn verdict(self, limits: &Limits, meal: &Values, room: i64) -> Verdict {
        let Alone {
            level,
            reason,
            causes,
        } = self.alone(meal);
        Verdict {
            level,
            reason,
            causes,
            portion: portion(hundredths(meal.fat_high), room),
            meal_so_far: None,
            too_fat: Fat::of(limits, meal).is_over(),
            alone: None,
        }
    }
}

/// Judges food: by the fat of the meal it is a part of, by what is left of the
/// day and by flags, `None` when nobody looked for them.
pub fn verdict(limits: &Limits, meal: &Values, flags: Option<&Flags>, before: &Before) -> Verdict {
    let so_far = Some(before.meal).filter(|so_far| so_far.entries > 0);
    let trifle = is_trifle(meal);
    let mut findings = Findings::of_fat(limits, meal, so_far.as_ref().filter(|_| !trifle));
    if !trifle && hundredths(meal.fat_high) > before.day_left(limits) {
        findings.add(Level::Careful, Cause::Day, before.over_day(limits, meal));
    }
    findings.add_flags(flags);
    let room = before.room(limits, hundredths(meal.fat_high));
    let verdict = findings.verdict(limits, meal, room);
    let is_innocent = !verdict.too_fat && before.is_over_without(limits, meal);
    Verdict {
        meal_so_far: so_far,
        alone: is_innocent.then(|| {
            let mut findings = Findings::of_fat(limits, meal, None);
            findings.add_flags(flags);
            findings.alone(meal)
        }),
        ..verdict
    }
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
        let before = Before {
            day: eaten,
            meal: MealSoFar::nothing(Meal::Lunch),
        };
        verdict(&LIMITS, &values, flags.as_ref(), &before)
    }

    /// Fat, likely and at most, after other courses of the lunch.
    fn course(fat: (f64, f64), before: &[Option<(f64, f64)>]) -> Verdict {
        let values = |(fat, fat_high)| Values {
            fat,
            fat_high,
            ..Values::default()
        };
        let mut meal = MealSoFar::nothing(Meal::Lunch);
        for eaten in before {
            meal.add(eaten.map(values).as_ref());
        }
        let day = meal.fat_high;
        let flags = Some(&Flags::default());
        verdict(&LIMITS, &values(fat), flags, &Before { day, meal })
    }

    /// Of all that was eaten at a meal.
    fn verdict_on_fat(limits: &Limits, eaten: &Values) -> Verdict {
        let mut meal = MealSoFar::nothing(Meal::Lunch);
        meal.add(Some(eaten));
        meal.verdict(limits).expect("a verdict")
    }

    #[test]
    fn a_course_counts_with_those_before_it() {
        let main = course((4.0, 5.0), &[Some((12.0, 14.0))]);
        assert_eq!((main.level, main.portion), (Level::Avoid, Some(0.0)));
        assert_eq!(main.causes, [Cause::MealSoFar]);
        assert_eq!(
            main.reason,
            "S tím, co už bylo k obědu, až 19 g tuku, limit na jídlo je 15 g."
        );
        let main = course((2.0, 3.0), &[Some((5.0, 6.0)), Some((2.0, 3.0))]);
        assert_eq!(main.causes, [Cause::MealSoFar]);
        assert_eq!(
            main.reason,
            "S tím, co už bylo k obědu, až 12 g tuku z 15 g na jídlo."
        );
        assert_eq!(main.portion, None);
        // Half of it fits into the 5 g that are left.
        let main = course((6.0, 10.0), &[Some((8.0, 10.0))]);
        assert_eq!((main.level, main.portion), (Level::Careful, Some(0.5)));
        // Too much by itself.
        let main = course((16.0, 20.0), &[Some((8.0, 10.0))]);
        assert_eq!(main.causes, [Cause::Meal]);
        // An apple after too much, also of the day.
        let apple = course((0.3, 1.0), &[Some((60.0, 60.0))]);
        assert_eq!((apple.level, apple.portion), (Level::Ok, None));
        assert_eq!(apple.meal_so_far.map(|so_far| so_far.fat), Some(60.0));
        let more = course((0.3, 1.1), &[Some((60.0, 60.0))]);
        assert_eq!((more.level, more.portion), (Level::Avoid, Some(0.0)));
        // Trifles count for what comes after them.
        let main = course((4.0, 5.0), &[Some((1.0, 1.0)); 12]);
        assert_eq!(main.causes, [Cause::MealSoFar]);
        let after_unknown = course((1.0, 2.0), &[None]).meal_so_far;
        assert_eq!(after_unknown.map(|so_far| so_far.missing), Some(1));
        assert_eq!(course((1.0, 2.0), &[]).meal_so_far, None);
    }

    #[test]
    fn harmless_food_is_not_blamed_for_the_meal_before_it() {
        let alone = |fat, before: &[Option<(f64, f64)>]| {
            let verdict = course(fat, before);
            verdict.alone.map(|alone| (alone.level, alone.reason))
        };
        let over = Some((67.0, 81.0));
        let soup = course((3.0, 5.0), &[over]);
        // What the limits say stays as it was.
        assert_eq!((soup.level, soup.portion), (Level::Avoid, Some(0.0)));
        assert_eq!(soup.causes, [Cause::MealSoFar, Cause::Day]);
        let own = soup.alone.expect("judged by itself");
        assert_eq!((own.level, own.causes), (Level::Ok, Vec::new()));
        assert_eq!(own.reason, "Nejvýš 5 g tuku.");
        // An apple too, and an unknown course before changes nothing.
        assert!(alone((0.2, 0.5), &[over]).is_some());
        assert!(alone((3.0, 5.0), &[over, None]).is_some());
        // Rather fat, but under the limit: never that it is fine.
        let near = alone((8.0, 12.0), &[over]).expect("judged by itself");
        assert_eq!(near.0, Level::Careful);
        assert_eq!(near.1, "Až 12 g tuku z 15 g na jídlo.");
        // Over the limit by itself, also only by the upper estimate.
        assert_eq!(alone((60.0, 75.0), &[over]), None);
        assert_eq!(alone((9.0, 15.1), &[over]), None);
        assert!(alone((9.0, 15.0), &[over]).is_some());
        // The one that takes the meal over the limit, also only the likely fat.
        assert_eq!(alone((4.0, 5.0), &[Some((12.0, 14.0))]), None);
        assert_eq!(alone((4.0, 5.0), &[Some((15.0, 15.0))]), None);
        assert_eq!(alone((6.0, 7.0), &[Some((12.0, 16.0))]), None);
        assert!(alone((2.0, 3.0), &[Some((12.0, 16.0))]).is_some());
        // The first one of a meal, or after one without values.
        assert_eq!(alone((3.0, 5.0), &[]), None);
        assert_eq!(alone((3.0, 5.0), &[None]), None);
    }

    #[test]
    fn food_that_ends_the_day_is_not_judged_by_itself() {
        let judge = |day, flags: Option<&Flags>| {
            let mut meal = MealSoFar::nothing(Meal::Lunch);
            let eaten = |fat| Values {
                fat,
                fat_high: fat,
                ..Values::default()
            };
            meal.add(Some(&eaten(20.0)));
            verdict(&LIMITS, &eaten(5.0), flags, &Before { day, meal })
        };
        let none = Flags::default();
        assert!(judge(45.0, Some(&none)).alone.is_some());
        assert_eq!(judge(45.1, Some(&none)).alone, None);
        assert_eq!(judge(50.0, Some(&none)).alone, None);
        assert!(judge(50.1, Some(&none)).alone.is_some());
        // Nobody knows whether it is fried, or it is.
        for (flags, cause) in [
            (None, Cause::UnknownFlags),
            (Some([Flag::Fried].into_iter().collect()), Cause::Flags),
        ] {
            let alone = judge(60.0, flags.as_ref()).alone.expect("judged");
            assert_eq!((alone.level, alone.causes), (Level::Careful, vec![cause]));
        }
        assert_eq!(judge(60.0, Some(&none)).doubted().alone, None);
        assert_eq!(judge(60.0, Some(&none)).incomplete().alone, None);
    }

    #[test]
    fn says_what_is_left_now_and_which_limit_is_spent() {
        for (meal, day, left, spent) in [
            (3.0, 32.0, 12.0, None),
            (3.0, 44.0, 6.0, None),
            (0.0, 0.0, 15.0, None),
            (14.9, 20.0, 0.1, None),
            (15.0, 20.0, 0.0, Some(Spent::Meal)),
            (86.0, 115.0, 0.0, Some(Spent::Day)),
            (0.0, 50.0, 0.0, Some(Spent::Day)),
        ] {
            let mut so_far = MealSoFar::nothing(Meal::Lunch);
            so_far.add(Some(&Values {
                fat_high: meal,
                ..Values::default()
            }));
            let before = Before { day, meal: so_far };
            let now = before.now(&LIMITS);
            assert_eq!((now.meal, now.left), (Meal::Lunch, left));
            assert_eq!(before.spent(&LIMITS), spent, "{meal} {day}");
        }
    }

    /// The meal is as bad as the worst of its courses. Only a trifle can make
    /// it worse without being told so.
    #[test]
    fn a_meal_and_its_courses_agree() {
        let fats = [0.0, 1.0, 1.1, 4.9, 5.1, 7.5, 10.0, 15.0, 15.1];
        let courses = fats.map(|fat: f64| (tenths(fat * 0.8), fat));
        for one in courses {
            for two in courses {
                for three in courses {
                    let trifle = [one, two, three]
                        .iter()
                        .any(|(_, high)| (0.1..=TRIFLE).contains(high));
                    let levels = [
                        course(one, &[]),
                        course(two, &[Some(one)]),
                        course(three, &[Some(one), Some(two)]),
                    ]
                    .map(|verdict| verdict.level);
                    let sum = Values {
                        fat: one.0 + two.0 + three.0,
                        fat_high: one.1 + two.1 + three.1,
                        ..Values::default()
                    };
                    let whole = verdict_on_fat(&LIMITS, &sum.rounded()).level;
                    let worst = levels.into_iter().max().expect("three");
                    let agree = worst == whole || trifle && worst < whole;
                    assert!(agree, "{one:?} {two:?} {three:?}");
                }
            }
        }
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
            "Zkontroluj, jestli to není smažené nebo ostré."
        );
        // The number says it all.
        let over = judge(3.0, 4.0, None, 48.0);
        assert_eq!(
            over.reason,
            "S tím, co už ten den bylo, je to až 52 g tuku, limit na den je 50 g."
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
            // Sums that are not exact in binary.
            (0.3, 49.7, None),
            (1.3, 48.7, None),
            (1.5, 49.5, Some(0.33)),
        ] {
            let verdict = judge(1.0, fat_high, Some(&[]), eaten);
            assert_eq!(verdict.portion, expected, "{fat_high} after {eaten}");
        }
    }

    /// Rounded as an item is.
    fn in_100(fat: f64) -> impl Fn(f64) -> f64 {
        move |amount| tenths(fat * amount / 100.0)
    }

    #[test]
    fn what_is_left_of_a_meal_is_by_the_upper_fat_and_never_below_zero() {
        let left = |fat, fat_high| {
            let mut so_far = MealSoFar::nothing(Meal::Lunch);
            so_far.add(Some(&Values {
                fat,
                fat_high,
                ..Values::default()
            }));
            so_far.left(&LIMITS)
        };
        assert_eq!(left(4.0, 6.0), 9.0);
        assert_eq!(left(10.0, 20.0), 0.0);
        assert_eq!(LIMITS.left(60.0), 0.0);
    }

    #[test]
    fn the_largest_amount_is_the_last_that_fits() {
        for (fat, meal, day, expected) in [
            // 15 g for the meal, 5 of them left, 2 of the day left.
            (3.0, 0.0, 0.0, Some(501.0)),
            (3.0, 10.0, 10.0, Some(168.0)),
            (3.0, 0.0, 48.0, Some(68.0)),
            (100.0, 0.0, 0.0, Some(15.0)),
            // One gram is left of the day, or of the meal.
            (3.0, 0.0, 49.0, Some(34.0)),
            (100.0, 14.0, 20.0, Some(1.0)),
            (0.1, 0.0, 0.0, None),
            (0.0, 15.0, 60.0, None),
        ] {
            let mut so_far = MealSoFar::nothing(Meal::Lunch);
            so_far.add(Some(&Values {
                fat: meal,
                fat_high: meal,
                ..Values::default()
            }));
            let before = Before { day, meal: so_far };
            let largest = largest(&LIMITS, in_100(fat), &before, 5000.0);
            assert_eq!(largest, expected, "{fat} after {meal} and {day}");
            let Some(amount) = largest else { continue };
            let portion = |amount: f64| {
                let fat = tenths(fat * amount / 100.0);
                let values = Values {
                    fat,
                    fat_high: fat,
                    ..Values::default()
                };
                verdict(&LIMITS, &values, None, &before).portion
            };
            assert_eq!(portion(amount), None);
            assert!(portion(amount + 1.0).is_some());
        }
    }

    #[test]
    fn with_nothing_left_no_amount_is_offered() {
        for (meal, day) in [
            // The day is over the limit, just at it, and so is the meal.
            (0.0, 60.0),
            (0.0, 50.0),
            (20.0, 20.0),
            (15.0, 15.0),
        ] {
            let mut so_far = MealSoFar::nothing(Meal::Lunch);
            so_far.add(Some(&Values {
                fat: meal,
                fat_high: meal,
                ..Values::default()
            }));
            let before = Before { day, meal: so_far };
            let most = |fat| largest(&LIMITS, in_100(fat), &before, 5000.0);
            for fat in [0.1, 3.0, 100.0] {
                assert_eq!(most(fat), Some(0.0), "{fat} after {meal} and {day}");
            }
            assert_eq!(most(0.0), None);
            // An apple is still fine.
            let trifle = Values {
                fat: 0.4,
                fat_high: 0.4,
                ..Values::default()
            };
            let verdict = verdict(&LIMITS, &trifle, Some(&Flags::default()), &before);
            assert_eq!(verdict.level, Level::Ok);
        }
    }

    #[test]
    fn names_the_causes_in_the_order_of_the_sentence() {
        for (verdict, expected) in [
            (judge(3.0, 4.0, Some(&[]), 0.0), &[][..]),
            (judge(3.0, 10.1, Some(&[]), 0.0), &[Cause::Meal]),
            (
                judge(3.0, 4.0, None, 48.0),
                &[Cause::Day, Cause::UnknownFlags],
            ),
            (
                judge(16.0, 20.0, Some(&[Flag::Fried]), 48.0),
                &[Cause::Meal, Cause::Day, Cause::Flags],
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
            "Až 22,5 g tuku, limit na jídlo je 15 g; \
             s tím, co už ten den bylo, je to až 62,5 g tuku, limit na den je 50 g; \
             smažené, smetana."
        );
        assert_eq!(
            judge(12.0, 22.5, Some(&[]), 0.0).reason,
            "Až 22,5 g tuku, limit na jídlo je 15 g."
        );
        assert_eq!(judge(3.0, 4.0, Some(&[]), 0.0).reason, "Nejvýš 4 g tuku.");
        // From a package it is known.
        for (fat, expected) in [
            (4.0, "4 g tuku."),
            (12.5, "12,5 g tuku z 15 g na jídlo."),
            (24.0, "24 g tuku, limit na jídlo je 15 g."),
        ] {
            assert_eq!(judge(fat, fat, Some(&[]), 0.0).reason, expected);
        }
    }
}
