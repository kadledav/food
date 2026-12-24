//! Where the weight goes. It jumps by a kilogram from day to day with water,
//! so what counts is a line through the weights of the last weeks.

use jiff::ToSpan;
use jiff::civil::Date;
use serde::Serialize;

use crate::error::AppError;
use crate::store::{Store, Weight};
use crate::target::{FADE_KG, Goal};
use crate::text::{decimal, month_and_year};

/// Which weights a line goes through and when they are enough to tell where
/// it goes. Weighing once a week is enough for both.
struct Reach {
    window_days: i32,
    min_weights: usize,
    min_span_days: f64,
}

/// For the trend and its change per week.
const LATELY: Reach = Reach {
    window_days: 28,
    min_weights: 4,
    min_span_days: 14.0,
};
/// For telling when a weight is reached: a small error of the slope makes
/// months there, so it takes longer to know.
const AHEAD: Reach = Reach {
    window_days: 56,
    min_weights: 6,
    min_span_days: 42.0,
};
/// For what is said about the weight on its own, so that a single day full of
/// water does not make it.
const STEADY: Reach = Reach {
    window_days: 28,
    min_weights: 3,
    min_span_days: 7.0,
};
/// In days squared: how much the line resists following a few days. Two
/// weights a day apart hardly tilt it, four weeks of them do almost fully.
const STIFFNESS: f64 = 30.0;
/// Usual jumps of a weight in kg: a few weights that happen to lie on a line
/// are not more certain than that.
const JUMPS: f64 = 0.4;
/// Water stays for days, so weights of the same ten days are no more certain
/// than one of them.
const WATER_DAYS: i32 = 10;
/// Errors of the slope to each side of the range. With this and the ten days
/// the range held in 70 to 97 % of simulated cases: weights every day, every
/// third day or once a week, losing 0.25 or 0.5 kg a week, jumps of 0.5 to
/// 0.8 kg that stay for days (correlation 0.7 to 0.85 from day to day). With
/// one error and independent days it was 24 to 43 % for daily weights.
const ERRORS: f64 = 1.8;
/// So near the target weight is reached: less and less is taken off there.
const NEAR_GOAL: f64 = 0.2;
/// Without a goal to lose or gain, so near is there.
const NEAR: f64 = 0.5;

/// A new weight this far from the trend, as a part of it and in kg, is
/// probably a slip of the finger. Each week without a weight adds some.
const UNUSUAL_SHARE: f64 = 0.04;
const UNUSUAL_KG: f64 = 3.0;
const UNUSUAL_A_WEEK: f64 = 1.0;
const UNUSUAL_AT_MOST: f64 = 0.2;
/// Nobody knows what will be later.
const MAX_DAYS: f64 = 730.0;

#[derive(Debug, Serialize)]
pub struct Trend {
    points: Vec<Point>,
    now: Option<Now>,
    goal: Option<Way>,
}

#[derive(Debug, Serialize)]
pub struct Point {
    date: Date,
    kg: f64,
    pub trend: f64,
}

/// Where the weight goes over some weeks.
#[derive(Debug, Clone, Copy)]
pub struct Course {
    /// In kg, and how much of it may well be wrong.
    pub per_day: f64,
    pub error: f64,
    /// From the first weight to the last one.
    pub days: i32,
}

#[derive(Debug, Serialize)]
pub struct Now {
    pub trend: f64,
    /// In kg, `None` with too few weights.
    per_week: Option<f64>,
}

/// To the weight the user wants.
#[derive(Debug, PartialEq, Serialize)]
struct Way {
    kg: f64,
    /// Whole or none: pages of 0.3.0 rely on both ends.
    estimate: Option<Estimate>,
    /// The near end when nobody can tell the far one.
    earliest: Option<Date>,
    /// Why there is no estimate.
    reason: Option<Reason>,
}

#[derive(Debug, PartialEq, Serialize)]
struct Estimate {
    from: Date,
    to: Date,
}

#[derive(Debug, PartialEq, Serialize)]
struct Reason {
    code: Code,
    message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Code {
    Reached,
    FewData,
    OtherWay,
    Unclear,
    /// It may be later than anybody can tell, though the likely day is not.
    NotBefore(#[serde(skip)] Date),
    TooFar,
}

impl Code {
    /// About the way to `kg`.
    fn message(self, kg: f64) -> String {
        let message = match self {
            Self::NotBefore(day) => {
                return format!(
                    "Na {} kg to při stejném tempu vychází nejdřív asi na {}, přesněji to zatím \
                     nejde říct.",
                    decimal(kg),
                    month_and_year(day)
                );
            }
            Self::Reached => "Na cílové váze už jsi.",
            Self::FewData => {
                "Na odhad je potřeba aspoň 6 vážení za posledních 8 týdnů a mezi prvním \
                 a posledním aspoň 6 týdnů."
            }
            Self::OtherWay => "Váha teď k cíli nesměřuje, proto odhad chybí.",
            Self::Unclear => {
                "Váha zatím kolísá víc, než se mění. Odhad přijde po dalších váženích."
            }
            Self::TooFar => {
                "Tímhle tempem by to trvalo déle než dva roky, tak daleko odhad nesahá."
            }
        };
        message.to_owned()
    }
}

/// A line through some weights, taken on one day.
#[derive(Debug, Clone, Copy)]
struct Line {
    kg: f64,
    per_day: f64,
    /// How much `per_day` may well be wrong.
    error: f64,
    /// Is it enough to tell `per_day`?
    enough: bool,
    span_days: f64,
}

/// `date` is one of the `weights`, which are in the order of days.
fn line(weights: &[Weight], date: Date, reach: &Reach) -> Line {
    let days_to = |other: Date| f64::from((other - date).get_days());
    let end = weights.partition_point(|weight| weight.date <= date);
    let start = weights[..end]
        .partition_point(|weight| days_to(weight.date) <= -f64::from(reach.window_days));
    let window = &weights[start..end];
    let count = window.len() as f64;
    let mean = |value: &dyn Fn(&Weight) -> f64| window.iter().map(value).sum::<f64>() / count;
    let (day, kg) = (mean(&|w| days_to(w.date)), mean(&|w| w.kg));
    let sum = |value: &dyn Fn(f64, f64) -> f64| {
        let parts = window
            .iter()
            .map(|w| value(days_to(w.date) - day, w.kg - kg));
        parts.sum::<f64>()
    };
    let spread = sum(&|x, _| x * x) + STIFFNESS;
    let per_day = sum(&|x, y| x * y) / spread;
    let off = sum(&|x, y| (y - per_day * x).powi(2));
    let jumps = (off / (count - 2.0).max(1.0)).sqrt().max(JUMPS);
    let span = window.first().map_or(0.0, |first| -days_to(first.date));
    let mut tens: Vec<_> = window
        .iter()
        .map(|w| (date - w.date).get_days() / WATER_DAYS)
        .collect();
    tens.dedup();
    Line {
        kg: kg - per_day * day,
        per_day,
        error: jumps * (count / tens.len() as f64).sqrt() / spread.sqrt(),
        enough: window.len() >= reach.min_weights && span >= reach.min_span_days,
        span_days: span,
    }
}

impl Line {
    fn now(&self) -> Now {
        Now {
            trend: hundredths(self.kg),
            per_week: self.enough.then(|| hundredths(self.per_day * 7.0)),
        }
    }

    /// When it comes from `kg` to `target`, `day` being the day of the line.
    fn reaches(
        &self,
        kg: f64,
        target: f64,
        goal: Option<Goal>,
        day: Date,
    ) -> Result<Estimate, Code> {
        let way = target - kg;
        if is_reached(kg, target, goal) {
            return Err(Code::Reached);
        }
        if !self.enough {
            return Err(Code::FewData);
        }
        let speed = self.per_day * way.signum();
        if speed <= 0.0 {
            return Err(Code::OtherWay);
        }
        let error = ERRORS * self.error;
        let slowest = speed - error;
        if slowest <= 0.0 {
            return Err(Code::Unclear);
        }
        if way.abs() / speed > MAX_DAYS {
            return Err(Code::TooFar);
        }
        // The last kilogram takes longer, see `FADE_KG`.
        let latest = ((way.abs() + FADE_KG) / slowest).ceil();
        let earliest = (way.abs() / (speed + error)).floor();
        // Both are whole numbers from 0 to `MAX_DAYS`.
        let after = |days: f64| day.saturating_add((days as i32).days());
        if latest > MAX_DAYS {
            return Err(Code::NotBefore(after(earliest)));
        }
        Ok(Estimate {
            from: after(earliest),
            to: after(latest),
        })
    }
}

/// Is who weighs `kg` there, or even past it?
pub fn is_reached(kg: f64, target: f64, goal: Option<Goal>) -> bool {
    let way = target - kg;
    match goal {
        Some(Goal::Lose) => way >= -NEAR_GOAL,
        Some(Goal::Gain) => way <= NEAR_GOAL,
        Some(Goal::Keep) | None => way.abs() < NEAR,
    }
}

fn since(day: Date, reach: &Reach) -> Date {
    day.saturating_sub(reach.window_days.days())
}

/// The weights that count for the trend on `day`: none when the last one is
/// too old.
fn lately(store: &Store, user: i64, day: Date) -> Result<Vec<Weight>, AppError> {
    let oldest = since(day, &LATELY);
    // The window of the last weight begins before that of the day.
    let mut weights = store.weights(user, since(oldest, &AHEAD), day)?;
    if weights.last().is_none_or(|last| last.date <= oldest) {
        weights.clear();
    }
    Ok(weights)
}

/// The trend at the last weight up to `day`, with the day of that weight.
pub fn now(store: &Store, user: i64, day: Date) -> Result<Option<(Date, Now)>, AppError> {
    let weights = lately(store, user, day)?;
    let last = weights.last().map(|last| last.date);
    Ok(last.map(|last| (last, line(&weights, last, &LATELY).now())))
}

/// The same as a number, `None` when a few weights make it.
pub fn steady(store: &Store, user: i64, day: Date) -> Result<Option<(Date, f64)>, AppError> {
    let weights = lately(store, user, day)?;
    let line = weights
        .last()
        .map(|last| (last.date, line(&weights, last.date, &STEADY)));
    Ok(line
        .filter(|(_, line)| line.enough)
        .map(|(day, line)| (day, hundredths(line.kg))))
}

/// Of all these weights, which are in the order of days; `None` without one.
pub fn course(weights: &[Weight]) -> Option<Course> {
    let (first, last) = weights.first().zip(weights.last())?;
    let reach = Reach {
        window_days: (last.date - first.date).get_days() + 1,
        min_weights: 0,
        min_span_days: 0.0,
    };
    let line = line(weights, last.date, &reach);
    Some(Course {
        per_day: line.per_day,
        error: line.error,
        days: line.span_days as i32,
    })
}

/// The weights of a period with their trend.
pub fn points(store: &Store, user: i64, from: Date, to: Date) -> Result<Vec<Point>, AppError> {
    let weights = store.weights(user, since(from, &LATELY), to)?;
    let shown = weights.iter().filter(|weight| weight.date >= from);
    let points = shown.map(|weight| Point {
        date: weight.date,
        kg: weight.kg,
        trend: hundredths(line(&weights, weight.date, &LATELY).kg),
    });
    Ok(points.collect())
}

/// The weight to count with on that day: the trend, or without one the
/// weight known then.
pub fn weight_on(store: &Store, user: i64, day: Date) -> Result<Option<f64>, AppError> {
    let weights = lately(store, user, day)?;
    match weights.last() {
        Some(last) => Ok(Some(hundredths(line(&weights, last.date, &LATELY).kg))),
        None => store.weight_on(user, day),
    }
}

/// What the scales showed last, unless it is too old for the trend.
pub fn last_weight(store: &Store, user: i64, day: Date) -> Result<Option<f64>, AppError> {
    Ok(lately(store, user, day)?.last().map(|weight| weight.kg))
}

/// A question to ask before `kg` is stored, when it is far from the weights
/// around that day.
pub fn doubt(store: &Store, user: i64, date: Date, kg: f64) -> Result<Option<String>, AppError> {
    let mut weights = store.weights(user, Date::MIN, Date::MAX)?;
    // The one that is being replaced says nothing.
    weights.retain(|weight| weight.date != date);
    let days = |weight: &Weight| (weight.date - date).get_days().abs();
    let Some(nearest) = weights.iter().min_by_key(|weight| days(weight)) else {
        return Ok(None);
    };
    let usual = line(&weights, nearest.date, &LATELY).kg;
    let weeks = f64::from(days(nearest)) / 7.0;
    let usually = (usual * UNUSUAL_SHARE).max(UNUSUAL_KG) + weeks * UNUSUAL_A_WEEK;
    let off = kg - usual;
    if off.abs() <= usually.min(usual * UNUSUAL_AT_MOST) {
        return Ok(None);
    }
    let than = if off > 0.0 { "víc" } else { "míň" };
    Ok(Some(format!(
        "{} kg je o {} kg {than} než obvykle. Je to správně?",
        decimal(kg),
        decimal(off.abs())
    )))
}

pub fn trend(
    store: &Store,
    user: i64,
    from: Date,
    to: Date,
    today: Date,
) -> Result<Trend, AppError> {
    let lately = lately(store, user, today)?;
    let last = lately.last().map(|last| {
        let of = |reach| line(&lately, last.date, reach);
        (last.date, of(&LATELY), of(&AHEAD))
    });
    let (_, profile) = store.profile(user)?;
    // Who keeps the weight is on no way.
    let wanted = profile
        .target_weight_kg
        .filter(|_| profile.goal != Some(Goal::Keep));
    let goal = wanted.map(|kg| {
        let estimate = match last {
            Some((day, now, ahead)) => ahead.reaches(now.kg, kg, profile.goal, day),
            None => Err(Code::FewData),
        };
        // The last weight may be some days old.
        let estimate = estimate.map(|Estimate { from, to }| Estimate {
            from: from.max(today),
            to: to.max(today),
        });
        let estimate = estimate.map_err(|code| match code {
            Code::NotBefore(day) => Code::NotBefore(day.max(today)),
            code => code,
        });
        Way {
            kg,
            earliest: match estimate {
                Err(Code::NotBefore(day)) => Some(day),
                _ => None,
            },
            reason: estimate.as_ref().err().map(|code| Reason {
                code: *code,
                message: code.message(kg),
            }),
            estimate: estimate.ok(),
        }
    });
    Ok(Trend {
        points: points(store, user, from, to)?,
        now: last.map(|(_, line, _)| line.now()),
        goal,
    })
}

fn hundredths(kg: f64) -> f64 {
    (kg * 100.0).round() / 100.0
}

#[cfg(test)]
mod tests {
    use super::*;

    const START: Date = Date::constant(2026, 3, 1);

    /// Weights on the days after `START`.
    fn weights(kg: impl Fn(f64) -> f64, days: impl IntoIterator<Item = i32>) -> Vec<Weight> {
        days.into_iter()
            .map(|day| Weight {
                date: START + day.days(),
                kg: kg(f64::from(day)),
            })
            .collect()
    }

    fn last(weights: &[Weight]) -> Line {
        line(weights, weights.last().expect("a weight").date, &LATELY)
    }

    fn ahead(weights: &[Weight]) -> Line {
        line(weights, weights.last().expect("a weight").date, &AHEAD)
    }

    /// A jump of a kilogram there and back.
    fn water(day: f64) -> f64 {
        if day % 2.0 == 0.0 { 0.5 } else { -0.5 }
    }

    #[test]
    fn water_hardly_moves_the_trend() {
        let steady = weights(|day| 80.0 + water(day), 0..28);
        for weight in &steady[1..] {
            let trend = line(&steady, weight.date, &LATELY).kg;
            assert!((trend - 80.0).abs() < 0.35, "{} {trend}", weight.date);
        }
        // One day with a large dinner.
        let mut jump = weights(|_| 80.0, 0..28);
        jump[27].kg = 82.0;
        assert!((last(&jump).kg - 80.0).abs() < 0.3, "{:?}", last(&jump));
    }

    #[test]
    fn tells_the_change_per_week_from_daily_and_from_weekly_weights() {
        let loss = |day: f64| 80.0 - day * 0.5 / 7.0;
        let daily = weights(|day| loss(day) + water(day), 0..60);
        let weekly = weights(loss, [0, 7, 14, 21]);
        // A week without weighing, then two weeks with gaps.
        let gaps = weights(loss, [0, 1, 2, 10, 13, 20, 27]);
        for weights in [&daily, &weekly, &gaps] {
            let line = last(weights);
            let per_week = line.per_day * 7.0;
            assert!(
                line.enough && (-0.55..=-0.4).contains(&per_week),
                "{per_week}"
            );
        }
        // No lag behind a steady change.
        let line = last(&daily);
        assert!((line.kg - loss(59.0)).abs() < 0.2, "{}", line.kg);
    }

    #[test]
    fn old_weights_do_not_count() {
        let mut long_ago = weights(|_| 95.0, 0..20);
        long_ago.extend(weights(|_| 80.0, [60]));
        let line = last(&long_ago);
        assert_eq!((line.kg, line.per_day, line.enough), (80.0, 0.0, false));
    }

    #[test]
    fn says_when_the_target_is_reached_or_why_not() {
        let loss = |a_week: f64| move |day: f64| 80.0 - day * a_week / 7.0;
        let long = weights(loss(0.5), 0..56);
        let line = ahead(&long);
        let reach = |line: &Line, kg| line.reaches(line.kg, kg, Some(Goal::Lose), START);
        // Three kilograms more, half of one a week.
        let Ok(Estimate { from, to }) = reach(&line, line.kg - 3.0) else {
            panic!("no estimate");
        };
        let exactly = START + 42.days();
        assert!(from < exactly && exactly < to, "{from} {to}");
        assert!(
            from > START + 28.days() && to < START + 90.days(),
            "{from} {to}"
        );

        assert_eq!(reach(&line, line.kg - 0.1), Err(Code::Reached));
        assert_eq!(reach(&line, 20.0), Err(Code::TooFar));
        let to = |kg, goal| line.reaches(line.kg, kg, goal, START);
        assert_eq!(to(85.0, Some(Goal::Gain)), Err(Code::OtherWay));
        assert_eq!(to(line.kg - 0.4, None), Err(Code::Reached));

        let still = ahead(&weights(|_| 80.0, 0..56));
        assert_eq!(reach(&still, 75.0), Err(Code::OtherWay));
        let slow = ahead(&weights(|day| loss(0.05)(day) + water(day), 0..56));
        assert_eq!(reach(&slow, 75.0), Err(Code::Unclear));
        for few in [&long[..42], &long[..3], &long[20..]] {
            assert_eq!(reach(&ahead(few), 70.0), Err(Code::FewData));
        }
    }

    #[test]
    fn it_is_too_far_only_when_the_likely_day_is() {
        // Loses 0.2 kg a week with 4.5 kg to go: about 22 weeks.
        let line = |a_week: f64, error: f64| Line {
            kg: 70.0,
            per_day: -a_week / 7.0,
            error: error / 7.0 / ERRORS,
            enough: true,
            span_days: 55.0,
        };
        let reach = |line: Line, kg: f64| line.reaches(70.0, 70.0 - kg, Some(Goal::Lose), START);
        assert!(reach(line(0.2, 0.1), 4.5).is_ok());
        // The slowest pace is 0.03 kg a week.
        let day = START + 85.days();
        assert_eq!(reach(line(0.2, 0.17), 4.5), Err(Code::NotBefore(day)));
        assert_eq!(
            Code::NotBefore(day).message(65.5),
            "Na 65,5 kg to při stejném tempu vychází nejdřív asi na květen 2026, přesněji to \
             zatím nejde říct."
        );
        // It may as well not lose at all.
        assert_eq!(reach(line(0.2, 0.2), 4.5), Err(Code::Unclear));
        // 21 kg are 105 weeks, 20 kg are 100.
        assert_eq!(reach(line(0.2, 0.01), 21.0), Err(Code::TooFar));
        assert_ne!(reach(line(0.2, 0.01), 20.0), Err(Code::TooFar));
    }

    /// The same numbers in every run, evenly between 0 and 1.
    struct Dice(u64);

    impl Dice {
        fn roll(&mut self) -> f64 {
            // Steele and Vigna's splitmix64.
            self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut n = self.0;
            n = (n ^ (n >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            n = (n ^ (n >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            ((n ^ (n >> 31)) >> 11) as f64 / (1_u64 << 53) as f64
        }

        /// About a normal deviation of one.
        fn jump(&mut self) -> f64 {
            (0..12).map(|_| self.roll()).sum::<f64>() - 6.0
        }
    }

    #[test]
    fn the_range_holds_though_water_stays_for_days() {
        let mut dice = Dice(1);
        for (every, a_week, sd, stays) in [
            (1, 0.5, 0.5, 0.7),
            (1, 0.25, 0.5, 0.7),
            (7, 0.5, 0.5, 0.7),
            (1, 0.5, 0.8, 0.85),
            (3, 0.5, 0.8, 0.85),
        ] {
            let (mut given, mut held) = (0, 0);
            for _ in 0..1000 {
                let mut water = dice.jump() * sd;
                let days: Vec<f64> = (0..56)
                    .map(|_| {
                        let new = dice.jump() * sd * f64::sqrt(1.0 - stays * stays);
                        water = water * stays + new;
                        water
                    })
                    .collect();
                let kg = |day: f64| 80.0 - day * a_week / 7.0 + days[day as usize];
                let weights = weights(kg, (0..56).step_by(every));
                let last = weights.last().expect("a weight").date;
                let real = 80.0 - f64::from((last - START).get_days()) * a_week / 7.0;
                let now = line(&weights, last, &LATELY).kg;
                let goal = Some(Goal::Lose);
                let range = ahead(&weights).reaches(now, real - 4.0, goal, last);
                if let Ok(Estimate { from, to }) = range {
                    let exactly = last + ((4.0 / a_week * 7.0) as i32).days();
                    given += 1;
                    held += i32::from(from <= exactly && exactly <= to);
                }
            }
            let share = f64::from(held) / f64::from(given);
            println!("{every} {a_week} {sd}: given {given}, held {share:.2}");
            assert!(
                given > 200 && share > 0.67,
                "{every} {a_week} {sd}: {given} {share}"
            );
        }
    }
}
