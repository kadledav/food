//! Sentences for a notification of the phone. All of them are composed here
//! and are short: only the start of a notification may be seen.

use jiff::civil::Date;

use crate::allowance::Left;
use crate::diet::{Cause, Level, Verdict};
use crate::estimate::Failure;
use crate::meal::Meal;
use crate::nutrition::Values;
use crate::overview::Brief;
use crate::text::decimal;

pub const TOO_OLD: &str = "Fotka je starší než týden, zapiš ji v aplikaci.";
pub const BAD_TIME: &str = "Datu ze zkratky nerozumím. Nastav v ní formát ISO 8601 i s časem.";
pub const FUTURE_WEIGHT: &str = "Datum váhy je v budoucnosti.";
pub const BAD_PHOTO: &str = "Fotka ze zkratky nedorazila celá. Zkus to znovu.";
pub const NO_THUMB: &str = "Zkratka poslala fotku bez náhledu. Oprav ji podle návodu v aplikaci.";
pub const BAD_WEIGHT: &str = "Váze ze zkratky nerozumím. Pošli ji v kilogramech.";
pub const NO_ADDRESS: &str = "Tuhle adresu aplikace nezná. Zkontroluj ji ve zkratce.";
pub const MEAL_DELETED: &str =
    "Tohle jídlo už bylo zapsané a pak smazané. Znovu ho zapiš v aplikaci.";
pub const QUESTION_DELETED: &str = "Tenhle dotaz už je smazaný. Polož nový v aplikaci.";
pub const THINKING: &str = "Ještě se to počítá. Odpověď najdeš za chvíli v aplikaci.";
pub const UNUSUAL_WEIGHT: &str =
    "Tahle váha je o dost jiná než obvykle. Jestli sedí, zapiš ji v aplikaci.";

// ── a meal ─────────────────────────────────────────────────────────────────

pub fn counting(meal: Meal) -> String {
    format!("{} se ještě počítají.", but_values(meal))
}

/// Of something eaten today, or on `day`. `missing` are the entries of today
/// that nobody knows the values of.
pub fn eaten(meal: Meal, day: Option<Date>, food: &Brief<'_>, missing: usize) -> String {
    let day_said = day.map_or_else(String::new, |day| format!(" {}", short(day)));
    let left = food.after.filter(|_| day.is_none());
    sentences([
        Some(format!("{}{day_said}: {}.", meal.czech(), described(food))),
        food.verdict
            .map(|verdict| format!("{}.", word_after(verdict))),
        left.and_then(|left| rest(&NOW, left, missing)),
    ])
}

pub fn not_estimated(meal: Meal, failure: Failure, from_photo: bool) -> String {
    match failure {
        Failure::NoFood if from_photo => {
            "Jídlo na fotce nevidím, mrkni na to v aplikaci.".to_owned()
        }
        Failure::NoFood => "Jídlo v tom textu nevidím, mrkni na to v aplikaci.".to_owned(),
        Failure::DailyLimit => format!(
            "{} chybí, dnešní počet rozborů je vyčerpaný.",
            but_values(meal)
        ),
        other => format!("{} chybí. {}", but_values(meal), other.message()),
    }
}

/// "Oběd je zapsaný, hodnoty"
fn but_values(meal: Meal) -> String {
    format!("{} je {}, hodnoty", meal.czech(), written(meal))
}

fn written(meal: Meal) -> &'static str {
    match meal {
        Meal::Lunch => "zapsaný",
        Meal::Breakfast
        | Meal::MorningSnack
        | Meal::AfternoonSnack
        | Meal::Dinner
        | Meal::LateSnack => "zapsaná",
    }
}

/// Nothing can be advised any more, only said what the meal was like. The
/// same words as in the diary.
fn word_after(verdict: &Verdict) -> &'static str {
    let has = |cause| verdict.causes.contains(&cause);
    match verdict.level {
        Level::Ok => "V pohodě",
        Level::Avoid => "Moc tuku",
        Level::Careful if is_only_asking(verdict) => "Tuk se vejde",
        Level::Careful if has(Cause::Meal) || has(Cause::MealSoFar) || has(Cause::Day) => {
            "Na hraně"
        }
        Level::Careful if has(Cause::Flags) => "Nešetrné",
        Level::Careful => "Nejisté",
    }
}

/// Nothing speaks against the food, only nobody knows how it was made.
fn is_only_asking(verdict: &Verdict) -> bool {
    verdict.causes == [Cause::UnknownFlags]
}

// ── a question ─────────────────────────────────────────────────────────────

/// About the most suitable dish; `others` are in the app.
pub fn advice(food: &Brief<'_>, others: usize, missing: usize) -> String {
    let word = food.verdict.map(|verdict| match verdict.level {
        Level::Ok => "V pohodě: ",
        Level::Careful if is_only_asking(verdict) => "Tuk se vejde: ",
        Level::Careful => "Opatrně: ",
        Level::Avoid => "Radši ne: ",
    });
    let start = format!("{}{}.", word.unwrap_or_default(), described(food));
    let part = food.verdict.and_then(|verdict| verdict.portion);
    let (why, effect) = match part {
        Some(part) => (None, Some(fitting(part).to_owned())),
        None => (
            food.verdict
                .filter(|verdict| verdict.level != Level::Ok)
                .map(|verdict| verdict.reason.clone()),
            food.after.and_then(|left| rest(&THEN, left, missing)),
        ),
    };
    sentences([Some(start), why, effect, more(others)])
}

pub fn no_advice(failure: Failure, from_photo: bool) -> String {
    match failure {
        Failure::NoFood if from_photo => "Jídlo na fotce nevidím, zkus ji vyfotit znovu.",
        Failure::NoFood => "Jídlo v tom textu nevidím, zkus ho popsat jinak.",
        Failure::DailyLimit => "Dnešní počet rozborů je vyčerpaný, zkus to zítra.",
        other => other.message(),
    }
    .to_owned()
}

/// How much of a portion fits, as `Verdict` says it.
fn fitting(portion: f64) -> &'static str {
    match portion {
        part if part > 0.7 => "Vejdou se nejvýš tři čtvrtiny.",
        part if part > 0.6 => "Vejdou se nejvýš dvě třetiny.",
        part if part > 0.4 => "Vejde se nejvýš půlka.",
        part if part > 0.3 => "Vejde se nejvýš třetina.",
        part if part > 0.2 => "Vejde se nejvýš čtvrtina.",
        _ => "Nevejde se ani čtvrtina.",
    }
}

fn more(others: usize) -> Option<String> {
    match others {
        0 => None,
        1 => Some("V aplikaci je ještě 1 další jídlo.".to_owned()),
        2..=4 => Some(format!("V aplikaci jsou ještě {others} další jídla.")),
        _ => Some(format!("V aplikaci je ještě {others} dalších jídel.")),
    }
}

// ── the day ────────────────────────────────────────────────────────────────

/// What a day has had.
pub struct SoFar<'a> {
    pub eaten: &'a Values,
    pub left: Left,
    pub missing: usize,
    pub is_empty: bool,
}

pub fn today(day: &SoFar<'_>, not_written: Option<Meal>) -> String {
    let meal = not_written.map(|meal| {
        let written = written(meal);
        format!("{} dnes ještě není {written}.", meal.czech())
    });
    let sum = rest(&NOW, day.left, day.missing).unwrap_or_else(|| {
        if day.is_empty {
            return "Dnes ještě není nic zapsané.".to_owned();
        }
        let kcal = decimal(day.eaten.kcal);
        let missing = missing_words(day.missing);
        format!("Dnes zatím {kcal} kcal a {}{missing}.", fat(day.eaten))
    });
    sentences([meal, Some(sum)])
}

// ── a weight ───────────────────────────────────────────────────────────────

/// `day` when it is not today, as in `already_weighed`.
pub fn weighed(kg: f64, day: Option<Date>) -> String {
    let on = day.map_or_else(String::new, |day| format!(" na {}", short(day)));
    let end = if day.is_some() { "" } else { "." };
    format!("Váha {} kg je zapsaná{on}{end}", decimal(kg))
}

pub fn already_weighed(kg: f64, day: Option<Date>) -> String {
    let on = day.map_or_else(|| "dnešek".to_owned(), short);
    format!("Pro {on} už je zapsaná váha {} kg.", decimal(kg))
}

// ── words ──────────────────────────────────────────────────────────────────

fn sentences<const N: usize>(parts: [Option<String>; N]) -> String {
    let parts: Vec<_> = parts.into_iter().flatten().collect();
    parts.join(" ")
}

/// "Kuře s rýží, 6 až 8 g tuku". The energy only when there is no verdict.
fn described(food: &Brief<'_>) -> String {
    let kcal = match food.verdict {
        Some(_) => String::new(),
        None => format!(" a {} kcal", decimal(food.values.kcal)),
    };
    format!("{}, {}{kcal}", food.title, fat(food.values))
}

fn fat(values: &Values) -> String {
    let (likely, high) = (decimal(values.fat), decimal(values.fat_high));
    if likely == high {
        format!("{high} g tuku")
    } else {
        format!("{likely} až {high} g tuku")
    }
}

fn short(day: Date) -> String {
    format!("{}. {}.", day.day(), day.month())
}

/// Words for what is left now, or will be.
struct Tense {
    one: &'static str,
    /// For 2 to 4.
    few: &'static str,
    nothing: &'static str,
}

const NOW: Tense = Tense {
    one: "Dnes zbývá",
    few: "Dnes zbývají",
    nothing: "Na dnešek už nezbývá",
};
const THEN: Tense = Tense {
    one: "Pak dnes zbude",
    few: "Pak dnes zbudou",
    nothing: "Pak už na dnešek nezbude",
};

/// `None` when nothing is counted: neither the diet nor a target.
fn rest(tense: &Tense, left: Left, missing: usize) -> Option<String> {
    let counted = [
        left.fat.map(|fat| (fat, "g tuku", "žádný tuk")),
        left.kcal.map(|kcal| (kcal, "kcal", "žádná energie")),
    ];
    let counted = counted.into_iter().flatten();
    let (some, none): (Vec<_>, Vec<_>) = counted.partition(|(amount, ..)| *amount > 0.0);
    let none = match none[..] {
        [] => None,
        [(.., nothing)] => Some(nothing),
        _ => Some("žádný tuk ani energie"),
    };
    let Some((first, ..)) = some.first() else {
        return none.map(|nothing| format!("{} {nothing}.", tense.nothing));
    };
    let start = if missing > 0 {
        format!("{} míň než", tense.one)
    } else if [2.0, 3.0, 4.0].contains(first) {
        tense.few.to_owned()
    } else {
        tense.one.to_owned()
    };
    let amounts = some
        .iter()
        .map(|(amount, unit, _)| format!("{} {unit}", decimal(*amount)));
    let parts: Vec<_> = amounts.chain(none.map(str::to_owned)).collect();
    Some(format!(
        "{start} {}{}.",
        parts.join(" a "),
        missing_words(missing)
    ))
}

fn missing_words(count: usize) -> String {
    let meals = match count {
        0 => return String::new(),
        1 => "jednoho jídla".to_owned(),
        2 => "dvou jídel".to_owned(),
        3 => "tří jídel".to_owned(),
        4 => "čtyř jídel".to_owned(),
        _ => format!("{count} jídel"),
    };
    format!(", u {meals} chybí hodnoty")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diet::{Before, Limits, MealSoFar, verdict};
    use crate::nutrition::{Flag, Flags};

    fn values(fat: f64, fat_high: f64) -> Values {
        Values {
            kcal: 435.0,
            fat,
            fat_high,
            ..Values::default()
        }
    }

    fn judged(values: &Values, flags: Option<&[Flag]>, before: f64) -> Verdict {
        let flags = flags.map(|flags| flags.iter().copied().collect::<Flags>());
        let before = Before {
            day: before,
            meal: MealSoFar::nothing(Meal::Lunch),
        };
        verdict(&Limits::default(), values, flags.as_ref(), &before)
    }

    fn left(fat: f64, kcal: f64) -> Option<Left> {
        Some(Left {
            fat: Some(fat),
            kcal: Some(kcal),
        })
    }

    #[test]
    fn what_is_left_agrees_with_its_number() {
        let said = |tense, fat: Option<f64>, kcal: Option<f64>, missing| {
            rest(tense, Left { fat, kcal }, missing).unwrap_or_default()
        };
        for (fat, kcal, missing, expected) in [
            (
                Some(21.0),
                Some(640.0),
                0,
                "Dnes zbývá 21 g tuku a 640 kcal.",
            ),
            (Some(1.0), None, 0, "Dnes zbývá 1 g tuku."),
            (Some(2.0), None, 0, "Dnes zbývají 2 g tuku."),
            (Some(4.0), Some(5.0), 0, "Dnes zbývají 4 g tuku a 5 kcal."),
            (Some(5.0), None, 0, "Dnes zbývá 5 g tuku."),
            (Some(2.5), None, 0, "Dnes zbývá 2,5 g tuku."),
            (Some(22.0), None, 0, "Dnes zbývá 22 g tuku."),
            (None, Some(3.0), 0, "Dnes zbývají 3 kcal."),
            (
                Some(0.0),
                Some(640.0),
                0,
                "Dnes zbývá 640 kcal a žádný tuk.",
            ),
            (
                Some(9.0),
                Some(0.0),
                0,
                "Dnes zbývá 9 g tuku a žádná energie.",
            ),
            (
                Some(0.0),
                Some(0.0),
                2,
                "Na dnešek už nezbývá žádný tuk ani energie.",
            ),
            (Some(0.0), None, 0, "Na dnešek už nezbývá žádný tuk."),
            (None, Some(0.0), 0, "Na dnešek už nezbývá žádná energie."),
            (None, None, 3, ""),
            (
                Some(2.0),
                None,
                1,
                "Dnes zbývá míň než 2 g tuku, u jednoho jídla chybí hodnoty.",
            ),
            (
                Some(8.0),
                None,
                2,
                "Dnes zbývá míň než 8 g tuku, u dvou jídel chybí hodnoty.",
            ),
            (
                Some(8.0),
                None,
                5,
                "Dnes zbývá míň než 8 g tuku, u 5 jídel chybí hodnoty.",
            ),
        ] {
            assert_eq!(said(&NOW, fat, kcal, missing), expected);
        }
        assert_eq!(said(&THEN, Some(2.0), None, 0), "Pak dnes zbudou 2 g tuku.");
        assert_eq!(
            said(&THEN, Some(0.0), None, 0),
            "Pak už na dnešek nezbude žádný tuk."
        );
    }

    #[test]
    fn a_meal_is_said_with_its_level() {
        let said = |fat, high, flags: Option<&[Flag]>, day| {
            let values = values(fat, high);
            let verdict = judged(&values, flags, 0.0);
            let food = Brief {
                title: "Kuře s rýží",
                values: &values,
                verdict: Some(&verdict),
                after: left(21.0, 640.0),
            };
            eaten(Meal::Lunch, day, &food, 0)
        };
        for (fat, high, flags, expected) in [
            (6.0, 8.0, Some(&[][..]), "6 až 8 g tuku. V pohodě."),
            (1.0, 1.0, Some(&[]), "1 g tuku. V pohodě."),
            (0.5, 2.0, Some(&[]), "0,5 až 2 g tuku. V pohodě."),
            (6.0, 8.0, None, "6 až 8 g tuku. Tuk se vejde."),
            (6.0, 8.0, Some(&[Flag::Fried]), "6 až 8 g tuku. Nešetrné."),
            (12.0, 16.5, Some(&[]), "12 až 16,5 g tuku. Na hraně."),
            (62.0, 75.0, Some(&[]), "62 až 75 g tuku. Moc tuku."),
        ] {
            assert_eq!(
                said(fat, high, flags, None),
                format!("Oběd: Kuře s rýží, {expected} Dnes zbývá 21 g tuku a 640 kcal.")
            );
        }
        assert_eq!(
            said(6.0, 8.0, Some(&[]), Some(Date::constant(2026, 3, 1))),
            "Oběd 1. 3.: Kuře s rýží, 6 až 8 g tuku. V pohodě."
        );
    }

    #[test]
    fn without_the_diet_there_is_the_energy_and_no_level() {
        let values = values(6.0, 8.0);
        let mut food = Brief {
            title: "Kuře",
            values: &values,
            verdict: None,
            after: Some(Left {
                fat: None,
                kcal: Some(640.0),
            }),
        };
        assert_eq!(
            eaten(Meal::Dinner, None, &food, 0),
            "Večeře: Kuře, 6 až 8 g tuku a 435 kcal. Dnes zbývá 640 kcal."
        );
        food.after = None;
        assert_eq!(advice(&food, 0, 0), "Kuře, 6 až 8 g tuku a 435 kcal.");
    }

    #[test]
    fn a_meal_without_values_agrees_with_its_kind() {
        assert_eq!(
            counting(Meal::Lunch),
            "Oběd je zapsaný, hodnoty se ještě počítají."
        );
        assert_eq!(
            counting(Meal::Breakfast),
            "Snídaně je zapsaná, hodnoty se ještě počítají."
        );
        for (failure, from_photo, expected) in [
            (
                Failure::NoFood,
                true,
                "Jídlo na fotce nevidím, mrkni na to v aplikaci.",
            ),
            (
                Failure::NoFood,
                false,
                "Jídlo v tom textu nevidím, mrkni na to v aplikaci.",
            ),
            (
                Failure::DailyLimit,
                true,
                "Večeře je zapsaná, hodnoty chybí, dnešní počet rozborů je vyčerpaný.",
            ),
            (
                Failure::Busy,
                true,
                "Večeře je zapsaná, hodnoty chybí. Claude je teď přetížený. Zkus to za chvíli.",
            ),
        ] {
            assert_eq!(not_estimated(Meal::Dinner, failure, from_photo), expected);
        }
    }

    #[test]
    fn advice_says_what_fits_or_what_will_be_left() {
        let said = |fat, high, flags: Option<&[Flag]>, before, others| {
            let values = values(fat, high);
            let verdict = judged(&values, flags, before);
            let food = Brief {
                title: "Sýr",
                values: &values,
                verdict: Some(&verdict),
                after: left(5.0, 205.0),
            };
            advice(&food, others, 0)
        };
        let after = "Pak dnes zbude 5 g tuku a 205 kcal.";
        for (fat, high, flags, before, expected) in [
            (
                4.0,
                8.0,
                Some(&[][..]),
                0.0,
                format!("V pohodě: Sýr, 4 až 8 g tuku. {after}"),
            ),
            (
                4.0,
                8.0,
                Some(&[Flag::Spicy]),
                0.0,
                format!("Opatrně: Sýr, 4 až 8 g tuku. Ostré. {after}"),
            ),
            (
                4.0,
                8.0,
                None,
                0.0,
                format!(
                    "Tuk se vejde: Sýr, 4 až 8 g tuku. \
                     Neví se, jestli je smažené, tučné nebo ostré. {after}"
                ),
            ),
            (
                31.0,
                60.0,
                Some(&[]),
                0.0,
                "Radši ne: Sýr, 31 až 60 g tuku. Vejde se nejvýš čtvrtina.".to_owned(),
            ),
            (
                62.0,
                75.0,
                Some(&[]),
                0.0,
                "Radši ne: Sýr, 62 až 75 g tuku. Nevejde se ani čtvrtina.".to_owned(),
            ),
            (
                6.0,
                8.0,
                Some(&[]),
                44.0,
                "Opatrně: Sýr, 6 až 8 g tuku. Vejdou se nejvýš tři čtvrtiny.".to_owned(),
            ),
        ] {
            assert_eq!(said(fat, high, flags, before, 0), expected);
        }
        for (others, expected) in [
            (1, " V aplikaci je ještě 1 další jídlo."),
            (2, " V aplikaci jsou ještě 2 další jídla."),
            (5, " V aplikaci je ještě 5 dalších jídel."),
        ] {
            assert!(said(4.0, 8.0, Some(&[]), 0.0, others).ends_with(expected));
        }
        for (part, expected) in [
            (0.67, "Vejdou se nejvýš dvě třetiny."),
            (0.5, "Vejde se nejvýš půlka."),
            (0.33, "Vejde se nejvýš třetina."),
        ] {
            assert_eq!(fitting(part), expected);
        }
    }

    #[test]
    fn a_day_says_what_is_not_written() {
        let eaten = values(6.0, 8.0);
        let mut day = SoFar {
            eaten: &eaten,
            left: Left {
                fat: Some(42.0),
                kcal: None,
            },
            missing: 0,
            is_empty: false,
        };
        assert_eq!(
            today(&day, Some(Meal::Lunch)),
            "Oběd dnes ještě není zapsaný. Dnes zbývá 42 g tuku."
        );
        assert_eq!(
            today(&day, Some(Meal::Dinner)),
            "Večeře dnes ještě není zapsaná. Dnes zbývá 42 g tuku."
        );
        day.left.fat = None;
        assert_eq!(today(&day, None), "Dnes zatím 435 kcal a 6 až 8 g tuku.");
        day.missing = 3;
        assert_eq!(
            today(&day, None),
            "Dnes zatím 435 kcal a 6 až 8 g tuku, u tří jídel chybí hodnoty."
        );
        day.is_empty = true;
        assert_eq!(today(&day, None), "Dnes ještě není nic zapsané.");
    }

    #[test]
    fn weights_have_a_comma_and_a_day() {
        let day = Some(Date::constant(2026, 12, 23));
        assert_eq!(weighed(81.5, None), "Váha 81,5 kg je zapsaná.");
        assert_eq!(weighed(82.0, day), "Váha 82 kg je zapsaná na 23. 12.");
        assert_eq!(
            already_weighed(81.5, None),
            "Pro dnešek už je zapsaná váha 81,5 kg."
        );
        assert_eq!(
            already_weighed(81.5, day),
            "Pro 23. 12. už je zapsaná váha 81,5 kg."
        );
    }
}
