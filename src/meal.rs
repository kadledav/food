//! When something was eaten: the time of day and the kind of meal.

use std::fmt;
use std::str::FromStr;

use jiff::ToSpan;
use jiff::civil::{Date, DateTime};
use serde::{Deserialize, Serialize};

/// Hours and minutes, written `HH:MM`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(into = "String", try_from = "String")]
pub struct Clock {
    minutes: u16,
}

/// In the order of the day.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Meal {
    Breakfast,
    MorningSnack,
    Lunch,
    AfternoonSnack,
    Dinner,
    LateSnack,
}

impl From<jiff::civil::Time> for Clock {
    fn from(time: jiff::civil::Time) -> Self {
        Self {
            minutes: u16::from(time.hour().unsigned_abs()) * 60
                + u16::from(time.minute().unsigned_abs()),
        }
    }
}

impl Clock {
    pub fn on(self, date: Date) -> DateTime {
        date.at(0, 0, 0, 0)
            .saturating_add(i64::from(self.minutes).minutes())
    }
}

impl fmt::Display for Clock {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:02}:{:02}", self.minutes / 60, self.minutes % 60)
    }
}

impl FromStr for Clock {
    type Err = &'static str;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let number = |part: &str, max: u16| {
            let valid = part.len() == 2 && part.bytes().all(|byte| byte.is_ascii_digit());
            part.parse::<u16>().ok().filter(|n| valid && *n <= max)
        };
        text.split_once(':')
            .and_then(|(hours, minutes)| Some(number(hours, 23)? * 60 + number(minutes, 59)?))
            .map(|minutes| Self { minutes })
            .ok_or("the time must be HH:MM")
    }
}

impl From<Clock> for String {
    fn from(clock: Clock) -> Self {
        clock.to_string()
    }
}

impl TryFrom<String> for Clock {
    type Error = &'static str;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        text.parse()
    }
}

impl Meal {
    /// Those that make a day; the others are snacks.
    pub const MAIN: [Self; 3] = [Self::Breakfast, Self::Lunch, Self::Dinner];
    /// The breakfast of a day without one: who gets up late eats it then.
    pub const LATE_BREAKFAST: Self = Self::MorningSnack;

    /// What people usually eat at this time.
    pub fn usual_at(clock: Clock) -> Self {
        match clock.minutes {
            240..570 => Self::Breakfast,
            570..660 => Self::MorningSnack,
            660..840 => Self::Lunch,
            840..1020 => Self::AfternoonSnack,
            1020..1260 => Self::Dinner,
            _ => Self::LateSnack,
        }
    }

    /// Do people eat the same food at both?
    pub fn is_like(self, other: Self) -> bool {
        let main = |meal| matches!(meal, Self::Lunch | Self::Dinner);
        let breakfast = |meal| meal == Self::Breakfast;
        main(self) == main(other) && breakfast(self) == breakfast(other)
    }

    pub fn czech(self) -> &'static str {
        match self {
            Self::Breakfast => "Snídaně",
            Self::MorningSnack => "Dopolední svačina",
            Self::Lunch => "Oběd",
            Self::AfternoonSnack => "Odpolední svačina",
            Self::Dinner => "Večeře",
            Self::LateSnack => "Pozdní svačina",
        }
    }

    /// As in "to have something for lunch".
    pub fn czech_for(self) -> &'static str {
        match self {
            Self::Breakfast => "ke snídani",
            Self::MorningSnack => "k dopolední svačině",
            Self::Lunch => "k obědu",
            Self::AfternoonSnack => "k odpolední svačině",
            Self::Dinner => "k večeři",
            Self::LateSnack => "k pozdní svačině",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_and_writes_only_whole_times() {
        assert_eq!(
            "07:05".parse::<Clock>().expect("a time").to_string(),
            "07:05"
        );
        for wrong in ["24:00", "7:05", "07:60", "0705", "+7:05", "", "07:05:00"] {
            assert!(wrong.parse::<Clock>().is_err(), "{wrong}");
        }
    }

    #[test]
    fn main_meals_and_snacks_are_alike() {
        assert!(Meal::Lunch.is_like(Meal::Dinner));
        assert!(Meal::MorningSnack.is_like(Meal::LateSnack));
        assert!(!Meal::Breakfast.is_like(Meal::MorningSnack));
        assert!(!Meal::Breakfast.is_like(Meal::Dinner));
        assert!(!Meal::Lunch.is_like(Meal::LateSnack));
    }

    #[test]
    fn something_is_eaten_for_a_meal() {
        assert_eq!(Meal::Breakfast.czech_for(), "ke snídani");
        assert_eq!(Meal::Lunch.czech_for(), "k obědu");
    }

    #[test]
    fn guesses_the_meal_from_the_hour() {
        for (time, meal) in [
            ("07:30", Meal::Breakfast),
            ("10:00", Meal::MorningSnack),
            ("12:15", Meal::Lunch),
            ("15:00", Meal::AfternoonSnack),
            ("18:45", Meal::Dinner),
            ("23:30", Meal::LateSnack),
            ("02:00", Meal::LateSnack),
        ] {
            assert_eq!(
                Meal::usual_at(time.parse().expect("a time")),
                meal,
                "{time}"
            );
        }
    }
}
