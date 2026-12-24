//! What repeats before troubles: counts to look at, not causes.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use jiff::civil::Date;
use serde::Serialize;

use crate::error::AppError;
use crate::nutrition::{Flag, tenths};
use crate::store::Store;
use crate::text::food_key;
use crate::trouble::{Troubles, WINDOW_HOURS};

/// Fewer may well be a coincidence.
const MIN_TROUBLES: usize = 3;
/// How many times as often as other meals it has to be before a trouble.
/// Otherwise everything that is eaten every day would be suspect.
const TIMES_AS_OFTEN: u64 = 2;
const LISTED: usize = 10;

#[derive(Debug, Serialize)]
pub struct Patterns {
    from: Date,
    to: Date,
    troubles: usize,
    window_hours: i64,
    minimum: usize,
    all: Count,
    meals: Vec<Named>,
    items: Vec<Named>,
    flags: Vec<Flagged>,
    fat: Option<Fat>,
}

/// How often something was eaten and how many of these times before a trouble.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
struct Count {
    times: u32,
    before: u32,
}

#[derive(Debug, Serialize)]
struct Named {
    name: String,
    #[serde(flatten)]
    compared: Compared,
}

#[derive(Debug, Serialize)]
struct Flagged {
    flag: Flag,
    #[serde(flatten)]
    compared: Compared,
}

#[derive(Debug, Clone, Copy, Serialize)]
struct Compared {
    #[serde(flatten)]
    count: Count,
    /// Meals without it.
    others: Count,
}

#[derive(Debug, Serialize)]
struct Fat {
    limit: f64,
    over: Count,
    within: Count,
    average_before: Option<f64>,
    average_others: Option<f64>,
}

impl Count {
    fn add(&mut self, before: bool) {
        self.times += 1;
        self.before += u32::from(before);
    }

    fn without(self, part: Self) -> Self {
        Self {
            times: self.times - part.times,
            before: self.before - part.before,
        }
    }
}

/// One food among the meals.
#[derive(Default)]
struct Group {
    /// As it was written last.
    name: String,
    count: Count,
    troubles: BTreeSet<i64>,
}

impl Group {
    fn add(&mut self, trouble: Option<i64>) {
        self.count.add(trouble.is_some());
        self.troubles.extend(trouble);
    }

    /// `None` when it does not stand out.
    fn compared(&self, all: Count) -> Option<Compared> {
        let (count, others) = (self.count, all.without(self.count));
        let share = |a: Count, b: Count| u64::from(a.before) * u64::from(b.times);
        let stands_out = self.troubles.len() >= MIN_TROUBLES
            && others.times > 0
            && share(count, others) >= share(others, count) * TIMES_AS_OFTEN;
        stands_out.then_some(Compared { count, others })
    }
}

/// From the highest share, then from the most cases.
fn listed<K, T>(
    groups: impl IntoIterator<Item = (K, Group)>,
    all: Count,
    show: impl Fn(K, String, Compared) -> T,
) -> Vec<T> {
    let mut found: Vec<_> = groups
        .into_iter()
        .filter_map(|(key, group)| {
            let compared = group.compared(all)?;
            Some((key, group.name, compared))
        })
        .collect();
    found.sort_by(|(_, name_a, a), (_, name_b, b)| {
        let share = |a: Count, b: Count| u64::from(a.before) * u64::from(b.times);
        share(b.count, a.count)
            .cmp(&share(a.count, b.count))
            .then(b.count.before.cmp(&a.count.before))
            .then_with(|| name_a.cmp(name_b))
    });
    let shown = found.into_iter().take(LISTED);
    shown
        .map(|(key, name, compared)| show(key, name, compared))
        .collect()
}

/// Counts of the meals and their fat.
#[derive(Default)]
struct Average {
    sum: f64,
    count: u32,
}

impl Average {
    fn add(&mut self, grams: f64) {
        self.sum += grams;
        self.count += 1;
    }

    fn get(&self) -> Option<f64> {
        (self.count > 0).then(|| tenths(self.sum / f64::from(self.count)))
    }
}

pub fn patterns(store: &Store, user: i64, from: Date, to: Date) -> Result<Patterns, AppError> {
    let limit = store.profile(user)?.1.diet.limits.meal;
    let count = store.troubles(user, from, to)?.len();
    let troubles = Troubles::after_meals(store, user, from, to)?;
    let mut all = Count::default();
    // Meals whose flags are known.
    let mut flagged = Count::default();
    let mut over = Count::default();
    let (mut before, mut others) = (Average::default(), Average::default());
    let mut meals: HashMap<String, Group> = HashMap::new();
    let mut items: HashMap<String, Group> = HashMap::new();
    let mut flags: BTreeMap<Flag, Group> = BTreeMap::new();
    store.each_eaten(user, from, to, |meal| {
        let trouble = troubles.of(&meal);
        all.add(trouble.is_some());
        let fat = meal.values.fat_high;
        if fat > limit {
            over.add(trouble.is_some());
        }
        let average = if trouble.is_some() {
            &mut before
        } else {
            &mut others
        };
        average.add(fat);
        // Each food once, however many items it is in.
        let names = meal.names.into_iter().map(|name| (food_key(&name), name));
        let names: BTreeMap<_, _> = names.collect();
        for (key, name) in names {
            let group = items.entry(key).or_default();
            group.add(trouble);
            group.name = name;
        }
        let group = meals.entry(food_key(&meal.title)).or_default();
        group.add(trouble);
        group.name = meal.title;
        if let Some(known) = meal.flags {
            flagged.add(trouble.is_some());
            for flag in known {
                flags.entry(flag).or_default().add(trouble);
            }
        }
    })?;
    // Names without a letter.
    meals.remove("");
    items.remove("");
    let enough = count >= MIN_TROUBLES;
    let named = |_, name, compared| Named { name, compared };
    Ok(Patterns {
        from,
        to,
        troubles: count,
        window_hours: WINDOW_HOURS,
        minimum: MIN_TROUBLES,
        all,
        meals: listed(meals, all, named),
        items: listed(items, all, named),
        flags: listed(flags, flagged, |flag, _, compared| Flagged {
            flag,
            compared,
        }),
        fat: enough.then(|| Fat {
            limit,
            over,
            within: all.without(over),
            average_before: before.get(),
            average_others: others.get(),
        }),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn group(times: u32, troubles: &[i64], all: Count) -> bool {
        let mut group = Group::default();
        for trouble in troubles {
            group.add(Some(*trouble));
        }
        for _ in troubles.len()..times as usize {
            group.add(None);
        }
        group.compared(all).is_some()
    }

    #[test]
    fn only_what_stands_out_is_told() {
        let all = Count {
            times: 100,
            before: 10,
        };
        assert!(group(5, &[1, 2, 3], all));
        assert!(!group(5, &[1, 2], all), "too few");
        assert!(!group(5, &[1, 1, 1, 2], all), "of two troubles only");
        // 5 of 30 against 5 of 70: 17 % and 7 %.
        assert!(group(30, &[1, 2, 3, 4, 5], all));
        // 5 of 45 against 5 of 55: eaten nearly every day.
        assert!(!group(45, &[1, 2, 3, 4, 5], all));
        let only = Count {
            times: 3,
            before: 3,
        };
        assert!(!group(3, &[1, 2, 3], only), "nothing to compare with");
    }
}
