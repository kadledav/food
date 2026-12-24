//! Where the weight goes. It jumps by a kilogram from day to day with water,
//! so what counts is a line through the weights of the last weeks.

use jiff::ToSpan;
use jiff::civil::Date;
use serde::Serialize;

use crate::error::AppError;
use crate::store::{Store, Weight};
use crate::target::Goal;

/// The line goes through the weights of so many days.
const WINDOW: i32 = 28;
/// The least for telling the change per week. Weighing once a week is enough.
const MIN_WEIGHTS: usize = 4;
const MIN_SPAN_DAYS: f64 = 14.0;
/// In days squared: how much the line resists following a few days. Two
/// weights a day apart hardly tilt it, four weeks of them do almost fully.
const STIFFNESS: f64 = 30.0;
/// Usual jumps of a weight in kg: a few weights that happen to lie on a line
/// are not more certain than that.
const JUMPS: f64 = 0.4;
/// Without a goal to lose or gain, so near is there.
const NEAR: f64 = 0.5;
/// Nobody knows what will be later.
const MAX_DAYS: f64 = 730.0;

#[derive(Debug, Serialize)]
pub struct Trend {
    points: Vec<Point>,
    now: Option<Now>,
    goal: Option<Way>,
}

#[derive(Debug, Serialize)]
struct Point {
    date: Date,
    kg: f64,
    trend: f64,
}

#[derive(Debug, Serialize)]
struct Now {
    trend: f64,
    /// In kg, `None` with too few weights.
    per_week: Option<f64>,
}

/// To the weight the user wants.
#[derive(Debug, PartialEq, Serialize)]
struct Way {
    kg: f64,
    estimate: Option<Estimate>,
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
    message: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Code {
    Reached,
    FewData,
    OtherWay,
    Unclear,
    TooFar,
}

impl Code {
    fn message(self) -> &'static str {
        match self {
            Self::Reached => "Na cílové váze už jsi.",
            Self::FewData => {
                "Na odhad je potřeba aspoň 4 vážení za posledních 28 dní a mezi prvním \
                 a posledním aspoň 14 dní."
            }
            Self::OtherWay => "Váha teď k cíli nesměřuje, proto odhad chybí.",
            Self::Unclear => {
                "Váha zatím kolísá víc, než se mění. Odhad přijde po dalších váženích."
            }
            Self::TooFar => {
                "Tímhle tempem by to trvalo déle než dva roky, tak daleko odhad nesahá."
            }
        }
    }
}

/// A line through some weights, taken on one day.
#[derive(Debug, Clone, Copy)]
struct Line {
    kg: f64,
    per_day: f64,
    /// How much `per_day` may be wrong.
    error: f64,
    /// Is it enough to tell `per_day`?
    enough: bool,
}

/// `date` is one of the `weights`, which are in the order of days.
fn line(weights: &[Weight], date: Date) -> Line {
    let days_to = |other: Date| f64::from((other - date).get_days());
    let end = weights.partition_point(|weight| weight.date <= date);
    let start = weights[..end].partition_point(|weight| days_to(weight.date) <= -f64::from(WINDOW));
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
    Line {
        kg: kg - per_day * day,
        per_day,
        error: jumps / spread.sqrt(),
        enough: window.len() >= MIN_WEIGHTS && span >= MIN_SPAN_DAYS,
    }
}

impl Line {
    /// When it comes to `target`, `day` being the day of the line.
    fn reaches(&self, target: f64, goal: Option<Goal>, day: Date) -> Result<Estimate, Code> {
        let way = target - self.kg;
        let reached = match goal {
            Some(Goal::Lose) => way >= 0.0,
            Some(Goal::Gain) => way <= 0.0,
            Some(Goal::Keep) | None => way.abs() < NEAR,
        };
        if reached {
            return Err(Code::Reached);
        }
        if !self.enough {
            return Err(Code::FewData);
        }
        let speed = self.per_day * way.signum();
        if speed <= 0.0 {
            return Err(Code::OtherWay);
        }
        let slowest = speed - self.error;
        if slowest <= 0.0 {
            return Err(Code::Unclear);
        }
        let latest = (way.abs() / slowest).ceil();
        if latest > MAX_DAYS {
            return Err(Code::TooFar);
        }
        let earliest = (way.abs() / (speed + self.error)).floor();
        // Both are whole numbers from 0 to `MAX_DAYS`.
        let after = |days: f64| day.saturating_add((days as i32).days());
        Ok(Estimate {
            from: after(earliest),
            to: after(latest),
        })
    }
}

pub fn trend(
    store: &Store,
    user: i64,
    from: Date,
    to: Date,
    today: Date,
) -> Result<Trend, AppError> {
    let since = |day: Date| day.saturating_sub(WINDOW.days());
    let shown = store.weights(user, since(from), to)?;
    let points = shown.iter().filter(|weight| weight.date >= from);
    let points = points.map(|weight| Point {
        date: weight.date,
        kg: weight.kg,
        trend: hundredths(line(&shown, weight.date).kg),
    });
    let points = points.collect();

    // The window of the last weight begins before that of today.
    let lately = store.weights(user, since(since(today)), today)?;
    let last = lately.last().filter(|last| last.date > since(today));
    let last = last.map(|last| (last.date, line(&lately, last.date)));
    let (_, profile) = store.profile(user)?;
    let goal = profile.target_weight_kg.map(|kg| {
        let estimate = match last {
            Some((day, line)) => line.reaches(kg, profile.goal, day),
            None => Err(Code::FewData),
        };
        Way {
            kg,
            reason: estimate.as_ref().err().map(|code| Reason {
                code: *code,
                message: code.message(),
            }),
            // The last weight may be some days old.
            estimate: estimate.ok().map(|Estimate { from, to }| Estimate {
                from: from.max(today),
                to: to.max(today),
            }),
        }
    });
    Ok(Trend {
        points,
        now: last.map(|(_, line)| Now {
            trend: hundredths(line.kg),
            per_week: line.enough.then(|| hundredths(line.per_day * 7.0)),
        }),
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
        line(weights, weights.last().expect("a weight").date)
    }

    /// A jump of a kilogram there and back.
    fn water(day: f64) -> f64 {
        if day % 2.0 == 0.0 { 0.5 } else { -0.5 }
    }

    #[test]
    fn water_hardly_moves_the_trend() {
        let steady = weights(|day| 80.0 + water(day), 0..28);
        for weight in &steady[1..] {
            let trend = line(&steady, weight.date).kg;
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
        let month = weights(loss(0.5), 0..28);
        let line = last(&month);
        let reach = |line: &Line, kg| line.reaches(kg, Some(Goal::Lose), START);
        // Three kilograms more, half of one a week.
        let Ok(Estimate { from, to }) = reach(&line, line.kg - 3.0) else {
            panic!("no estimate");
        };
        let exactly = START + 42.days();
        assert!(from < exactly && exactly < to, "{from} {to}");
        assert!(
            from > START + 25.days() && to < START + 70.days(),
            "{from} {to}"
        );

        assert_eq!(reach(&line, 78.5), Err(Code::Reached));
        assert_eq!(reach(&line, 30.0), Err(Code::TooFar));
        let gain = line.reaches(85.0, Some(Goal::Gain), START);
        assert_eq!(gain, Err(Code::OtherWay));
        assert_eq!(line.reaches(78.3, None, START), Err(Code::Reached));

        let still = last(&weights(|_| 80.0, 0..28));
        assert_eq!(reach(&still, 75.0), Err(Code::OtherWay));
        let slow = last(&weights(|day| loss(0.05)(day) + water(day), 0..28));
        assert_eq!(reach(&slow, 75.0), Err(Code::Unclear));
        for few in [&month[..14], &month[..3], &month[20..]] {
            assert_eq!(reach(&last(few), 75.0), Err(Code::FewData));
        }
    }
}
