//! How varied the food of whole days was: which groups of food were there, how
//! many plants, what was eaten again and again. Groups by the names of items,
//! see `food_groups`. A word about it only when the diary is sure enough; the
//! thresholds are our own choice, not those of any authority (requirements, L16).

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use jiff::civil::Date;
use serde::Serialize;

use crate::food_groups::{Food, Group, foods, mentioned};
use crate::meal::Meal;
use crate::store::EatenItem;

/// With fewer whole days nothing is said at all.
const ENOUGH: usize = 5;
/// From so many days on something may be said to be missing or repeated.
const SURE: usize = 10;
/// The same for what people do not eat every week.
const SURE_OF_RARE: usize = 14;
/// Less of a group in a day, in grams, is only a trace of it.
const SERVED: f64 = 15.0;
/// When the names do not tell of more of the energy, nothing follows from them.
const UNKNOWN: f64 = 0.25;
/// Of nine groups.
const MANY_GROUPS: usize = 7;
const GROUPS_A_DAY: usize = 5;
/// The groups that may be said to be missing, the most important first, and
/// from how many days on. Never any other: fat comes with nuts, and nobody has
/// to eat meat, eggs or milk.
const WANTED: [(Group, usize); 4] = [
    (Group::Vegetables, SURE),
    (Group::Fruit, SURE),
    (Group::Fish, SURE_OF_RARE),
    (Group::Legumes, SURE_OF_RARE),
];
/// Bread is eaten every day by nearly everybody.
const BREAD: &str = "pečivo";

/// All but `days` and `enough` is `None` with too few days.
#[derive(Debug, Default, Serialize)]
pub struct Variety {
    /// How many whole ones there are.
    days: usize,
    enough: bool,
    groups: Option<Vec<GroupDays>>,
    /// Different vegetables, fruit, legumes, nuts and seeds.
    plants: Option<usize>,
    /// Of the energy, of items whose names do not tell their group.
    unknown_share: Option<f64>,
    /// Is that so much that nothing is to be said?
    unclear: Option<bool>,
    says: Option<Says>,
    /// The one that is `without`.
    group: Option<Group>,
    repeated: Option<Repeated>,
    #[serde(skip)]
    is_varied: bool,
    /// The groups there is no trace of, see `WANTED`.
    #[serde(skip)]
    absent: Vec<Group>,
}

#[derive(Debug, PartialEq, Serialize)]
struct GroupDays {
    group: Group,
    days: usize,
}

/// The one thing to say.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Says {
    Varied,
    Without,
    Repeated,
}

/// What lunch or dinner was on most days.
#[derive(Debug, PartialEq, Serialize)]
struct Repeated {
    food: &'static str,
    days: usize,
}

/// Counts items of whole days, in any order. It holds a few numbers for each
/// day and only names of the table, however long the diary is.
pub struct Tally {
    /// Grams of each group, as in `Group::ALL`.
    days: BTreeMap<Date, [f64; Group::ALL.len()]>,
    /// Those that a name of any day as much as mentions, however little it was.
    traces: BTreeSet<Group>,
    plants: BTreeSet<&'static str>,
    /// The days with it for lunch or dinner.
    mains: BTreeMap<(Group, &'static str), BTreeSet<Date>>,
    kcal: f64,
    unknown_kcal: f64,
}

impl Tally {
    /// Items of other days than the whole ones do not count, they are only a
    /// trace of their groups.
    pub fn new(whole: impl Iterator<Item = Date>) -> Self {
        Self {
            days: whole.map(|date| (date, Default::default())).collect(),
            traces: BTreeSet::new(),
            plants: BTreeSet::new(),
            mains: BTreeMap::new(),
            kcal: 0.0,
            unknown_kcal: 0.0,
        }
    }

    pub fn add(&mut self, item: &EatenItem) {
        if WANTED.iter().any(|(group, _)| !self.traces.contains(group)) {
            let foods = mentioned(&item.name).unwrap_or_default();
            self.traces.extend(foods.iter().map(|food| food.group));
        }
        let Some(day) = self.days.get_mut(&item.date) else {
            return;
        };
        let foods = foods(&item.name);
        self.kcal += item.kcal;
        if foods.is_empty() {
            self.unknown_kcal += item.kcal;
        }
        for (grams, group) in day.iter_mut().zip(Group::ALL) {
            if foods.iter().any(|food| food.group == group) {
                *grams += item.grams;
            }
        }
        let is_main = matches!(item.meal, Meal::Lunch | Meal::Dinner) && item.grams >= SERVED;
        for food in foods.into_iter().filter(|food| !food.is_general) {
            if is_plant(food.group) {
                self.plants.insert(food.name);
            }
            if is_main && may_repeat(food) {
                let days = self.mains.entry((food.group, food.name)).or_default();
                days.insert(item.date);
            }
        }
    }

    pub fn finish(self) -> Variety {
        let days = self.days.len();
        if days < ENOUGH {
            return Variety {
                days,
                ..Variety::default()
            };
        }
        let served = |group: Group| {
            let has = move |grams: &&[f64; Group::ALL.len()]| grams[group as usize] >= SERVED;
            self.days.values().filter(has).count()
        };
        let groups = Group::ALL.map(|group| GroupDays {
            group,
            days: served(group),
        });
        let greens = [Group::Vegetables, Group::Fruit];
        let green_days = self.days.values();
        let green_days = green_days
            .filter(|grams| greens.iter().any(|group| grams[*group as usize] >= SERVED))
            .count();
        let share = if self.kcal > 0.0 {
            self.unknown_kcal / self.kcal
        } else {
            0.0
        };
        let unclear = share > UNKNOWN;
        let repeated = (!unclear && days >= SURE)
            .then(|| most_repeated(self.mains, days))
            .flatten();
        let is_varied = !unclear
            && repeated.is_none()
            && groups.iter().filter(|one| one.days > 0).count() >= MANY_GROUPS
            && greens.iter().all(|group| served(*group) > 0)
            && groups.iter().map(|one| one.days).sum::<usize>() >= GROUPS_A_DAY * days
            // Five days of seven.
            && green_days * 7 >= days * 5;
        let absent = WANTED
            .into_iter()
            .filter(|(group, sure)| days >= *sure && !self.traces.contains(group))
            .map(|(group, _)| group);
        Variety {
            days,
            enough: true,
            groups: Some(groups.into()),
            plants: Some(self.plants.len()),
            unknown_share: Some((share * 100.0).round() / 100.0),
            unclear: Some(unclear),
            repeated,
            is_varied,
            absent: absent.collect(),
            ..Variety::default()
        }
    }
}

impl Variety {
    /// The groups that may be said to be missing, the most important first;
    /// none when there is something else to say. Legumes bloat, so nothing
    /// about them with the `diet`.
    pub fn missing(&self, diet: bool) -> Vec<Group> {
        if self.is_varied || self.unclear != Some(false) {
            return Vec::new();
        }
        let mut absent = self.absent.clone();
        absent.retain(|group| !(diet && *group == Group::Legumes));
        absent
    }

    /// Chooses the one thing to say, with the group of `missing` that nothing
    /// speaks against. Without this it says nothing.
    pub fn conclude(&mut self, without: Option<Group>) {
        self.group = without;
        self.says = if self.is_varied {
            Some(Says::Varied)
        } else if without.is_some() {
            Some(Says::Without)
        } else {
            self.repeated.as_ref().map(|_| Says::Repeated)
        };
    }
}

fn is_plant(group: Group) -> bool {
    matches!(
        group,
        Group::Vegetables | Group::Fruit | Group::Legumes | Group::Nuts
    )
}

/// Only what a meal stands on.
fn may_repeat(food: &Food) -> bool {
    match food.group {
        Group::Meat | Group::Fish | Group::Eggs | Group::Legumes => true,
        Group::Sides => food.name != BREAD,
        Group::Vegetables | Group::Fruit | Group::Nuts | Group::Dairy => false,
    }
}

/// On more than a half of the `days`; of the same count the first by its group.
fn most_repeated(
    mains: BTreeMap<(Group, &'static str), BTreeSet<Date>>,
    days: usize,
) -> Option<Repeated> {
    let counts = mains.into_iter().map(|(food, on)| (on.len(), food));
    let (count, (_, food)) = counts.min_by_key(|(count, food)| (Reverse(*count), *food))?;
    (count * 2 > days).then_some(Repeated { food, days: count })
}

/// Do items of these names and grams bring enough of the group?
pub fn serves<'a>(items: impl Iterator<Item = (&'a str, f64)>, group: Group) -> bool {
    let of_group = items.filter(|(name, _)| foods(name).iter().any(|food| food.group == group));
    of_group.map(|(_, grams)| grams).sum::<f64>() >= SERVED
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Made-up days, a line each: breakfast / lunch / snack / dinner, with
    /// grams after each item.
    const VARIED: &str = "\
Ovesná kaše s jablkem 300 / Pečený losos 150; Brambory vařené 200; Listový salát 60 / Hruška 150 / Chléb s tvarohem 120; Paprika 80
Rohlík 86; Eidam 40; Rajče 100 / Čočková polévka 300; Kuřecí prsa 150; Rýže vařená 200 / Jogurt bílý 150; Borůvky 50 / Těstoviny s brokolicí 300
Míchaná vejce 120; Chléb 60 / Hovězí guláš 250; Houskový knedlík 150 / Banán 120 / Zeleninová polévka 300; Chléb 60
Müsli s jogurtem 200 / Krůtí maso na zelenině 300; Kuskus 150 / Vlašské ořechy 20 / Tvarohová pomazánka 60; Chléb 90; Okurka 80
Rohlík 86; Šunka 40 / Pečená treska 160; Bramborová kaše 200; Mrkvový salát 100 / Jablko 150 / Rizoto s houbami 300
Ovesná kaše s banánem 300 / Cizrna se špenátem 300 / Kefír 250 / Kuřecí polévka s nudlemi 300; Chléb 60
Chléb 60; Vejce vařené 60; Ředkvičky 50 / Vepřová pečeně 150; Zelí 150; Bramborový knedlík 150 / Mandarinky 150 / Těstoviny s rajčatovou omáčkou 300";
    const CHICKEN_AND_RICE: &str = "\
Rohlík 86; Šunka 40 / Kuřecí prsa 150; Rýže vařená 250 / Tyčinka 40 / Těstoviny 300
Rohlík 86; Šunka 40 / Kuře s rýží 400 / Sušenky 40 / Kuřecí stripsy 150; Hranolky 150
Rohlík 86; Eidam 40 / Kuřecí kari s rýží 400 / / Rohlík 86; Salám 40
Rohlík 86; Šunka 40 / Kuřecí maso v omáčce 200; Rýže 200 / Sušenky 40 / Těstoviny se sýrem 300
Rohlík 86; Šunka 40 / Smažená rýže s kuřecím masem 400 / / Pizza se šunkou 300";
    /// Every day the same, but with vegetables and fruit.
    const CHICKEN_WITH_GREENS: &str = "\
Rohlík 86; Eidam 40 / Kuře s rýží 400; Rajče 80 / Jablko 150 / Těstoviny s brokolicí 300";
    const NAMELESS: &str = "\
Rohlík 86 / Oběd v restauraci 500 / / Večeře 400
Káva 200 / Menu 500 / / Chléb 60
Rohlík 86 / Jídlo z krabičky 450 / / Směs 300";

    fn date(day: usize) -> Date {
        let day = i8::try_from(day).expect("a day of March");
        Date::constant(2026, 3, 1 + day)
    }

    fn item(day: usize, meal: Meal, name: &str, grams: f64) -> EatenItem {
        EatenItem {
            date: date(day),
            meal,
            name: name.to_owned(),
            grams,
            kcal: grams * 1.5,
        }
    }

    /// So many days of a menu, again from its beginning when it is over.
    fn eaten(menu: &str, days: usize) -> Vec<EatenItem> {
        let meals = [
            Meal::Breakfast,
            Meal::Lunch,
            Meal::AfternoonSnack,
            Meal::Dinner,
        ];
        let mut items = Vec::new();
        for (day, line) in menu.lines().cycle().take(days).enumerate() {
            for (meal, foods) in meals.into_iter().zip(line.split('/')) {
                for food in foods.split(';').map(str::trim).filter(|f| !f.is_empty()) {
                    let (name, grams) = food.rsplit_once(' ').expect("grams");
                    items.push(item(day, meal, name, grams.parse().expect("a number")));
                }
            }
        }
        items
    }

    fn of_items(items: &[EatenItem], days: usize) -> Variety {
        let mut tally = Tally::new((0..days).map(date));
        for item in items {
            tally.add(item);
        }
        tally.finish()
    }

    fn of(menu: &str, days: usize) -> Variety {
        of_items(&eaten(menu, days), days)
    }

    /// What it says when nothing speaks against any group.
    fn said(mut variety: Variety) -> (Option<Says>, Option<Group>) {
        let missing = variety.missing(false);
        variety.conclude(missing.first().copied());
        (variety.says, variety.group)
    }

    fn counts(variety: &Variety) -> Vec<usize> {
        let groups = variety.groups.iter().flatten();
        groups.map(|one| one.days).collect()
    }

    #[test]
    fn four_days_say_nothing_and_five_count() {
        let few = of(VARIED, 4);
        assert_eq!((few.days, few.enough), (4, false));
        assert!(few.groups.is_none() && few.plants.is_none() && few.unknown_share.is_none());
        assert_eq!(said(few), (None, None));

        let same = of(CHICKEN_AND_RICE, 5);
        assert_eq!((same.days, same.enough), (5, true));
        assert_eq!(counts(&same), [0, 0, 0, 0, 2, 0, 0, 5, 5]);
        assert_eq!((same.plants, same.unknown_share), (Some(0), Some(0.03)));
        assert_eq!(same.repeated, None);
        assert_eq!(said(same), (None, None), "too early for any word");
    }

    #[test]
    fn a_varied_week_is_praised() {
        let week = of(VARIED, 7);
        assert_eq!(counts(&week), [7, 6, 2, 1, 4, 2, 2, 6, 7]);
        assert_eq!(week.plants, Some(17));
        assert_eq!(said(week), (Some(Says::Varied), None));
        assert_eq!(said(of(VARIED, 14)), (Some(Says::Varied), None));
        // Not with vegetables or fruit on four days of seven only.
        let mut items = eaten(VARIED, 7);
        items.retain(|item| {
            let foods = foods(&item.name);
            let is_green = |food: &&Food| matches!(food.group, Group::Vegetables | Group::Fruit);
            item.date < date(4) || !foods.iter().any(is_green)
        });
        assert_eq!(said(of_items(&items, 7)), (None, None));
    }

    /// Days with these groups each, by a letter, all of them only as a snack.
    fn of_groups(days: &[&str]) -> Variety {
        let name = |letter| match letter {
            'v' => "Rajče",
            'f' => "Jablko",
            'l' => "Čočka",
            'n' => "Mandle",
            'd' => "Jogurt",
            'e' => "Vejce",
            'm' => "Kuře",
            's' => "Rýže",
            _ => panic!("a group"),
        };
        let mut items = Vec::new();
        for (day, groups) in days.iter().enumerate() {
            let foods = groups.chars().map(name);
            items.extend(foods.map(|food| item(day, Meal::AfternoonSnack, food, 100.0)));
        }
        of_items(&items, days.len())
    }

    /// Each time only one of the conditions is missing, and by one.
    #[test]
    fn varied_is_only_what_meets_every_threshold() {
        let is_varied = |days: [&str; 7]| said(of_groups(&days)).0 == Some(Says::Varied);
        // Seven groups, 35 in seven days, vegetables or fruit on five of them.
        let just = [
            "vdems", "fdems", "vdems", "vdems", "vdems", "ldems", "ldems",
        ];
        assert!(is_varied(just));
        let changed = |day: usize, groups| {
            let mut days = just;
            days[day] = groups;
            days
        };
        assert!(!is_varied(changed(0, "vdem")), "34 in seven days");
        assert!(!is_varied(changed(4, "ldems")), "greens on four days");
        assert!(!is_varied(["vfdem"; 7]), "five groups");
        let six = [
            "vdems", "fdems", "vdems", "vdems", "vdems", "vdems", "vdems",
        ];
        assert!(!is_varied(six), "six groups");
        assert!(!is_varied(changed(1, "vdemn")), "no fruit");
        let no_vegetables = [
            "fdems", "fdems", "fdems", "fdems", "fdemn", "ldems", "ldems",
        ];
        assert!(!is_varied(no_vegetables), "no vegetables");
    }

    #[test]
    fn a_trace_is_enough_not_to_be_missing() {
        let with = |day, name, grams| {
            let mut items = eaten(CHICKEN_WITH_GREENS, 14);
            items.push(item(day, Meal::Dinner, name, grams));
            of_items(&items, 14).missing(false)
        };
        assert_eq!(with(3, "Okurka", 14.0), [Group::Fish, Group::Legumes]);
        for name in ["Tuňák", "Rybí omáčka", "Kuře nebo losos"] {
            assert_eq!(with(3, name, 1.0), [Group::Legumes], "{name}");
        }
        // Also on a day that is not whole, but not what was left out.
        assert_eq!(with(20, "Losos", 150.0), [Group::Legumes]);
        let without = with(3, "Salát bez tuňáka", 200.0);
        assert_eq!(without, [Group::Fish, Group::Legumes]);
    }

    /// The names of the review, for lunch in turns.
    #[test]
    fn words_of_a_shape_do_not_repeat() {
        for lunches in [
            ["Květákový řízek", "Celerový řízek", "Sýrový řízek"],
            ["Kuřecí řízek", "Krůtí řízek", "Rybí řízek"],
            ["Tofu steak", "Květákový steak", "Lososový steak"],
            ["Uzené tofu", "Uzený sýr", "Uzený losos"],
            ["Kuřecí nudličky", "Vepřové nudličky", "Krůtí nudličky"],
        ] {
            let lunch = |day: usize| item(day, Meal::Lunch, lunches[day % 3], 200.0);
            let items: Vec<_> = (0..12).map(lunch).collect();
            assert_eq!(of_items(&items, 12).repeated, None, "{lunches:?}");
        }
    }

    #[test]
    fn what_is_missing_is_told_only_after_enough_days() {
        let without = |menu, days| said(of(menu, days));
        assert_eq!(without(CHICKEN_AND_RICE, 9), (None, None));
        for days in [10, 15] {
            let vegetables = (Some(Says::Without), Some(Group::Vegetables));
            assert_eq!(without(CHICKEN_AND_RICE, days), vegetables);
        }
        // Fish are not eaten every week.
        let repeated = (Some(Says::Repeated), None);
        assert_eq!(without(CHICKEN_WITH_GREENS, 13), repeated);
        let fish = (Some(Says::Without), Some(Group::Fish));
        assert_eq!(without(CHICKEN_WITH_GREENS, 14), fish);
        // Never about any other group, nor about legumes with the diet.
        let variety = of(CHICKEN_WITH_GREENS, 14);
        assert_eq!(counts(&variety)[Group::Eggs as usize], 0);
        assert_eq!(variety.missing(false), [Group::Fish, Group::Legumes]);
        assert_eq!(variety.missing(true), [Group::Fish]);
    }

    #[test]
    fn what_repeats_is_told_when_nothing_may_be_missing() {
        let mut variety = of(CHICKEN_WITH_GREENS, 14);
        variety.conclude(None);
        assert_eq!((variety.says, variety.group), (Some(Says::Repeated), None));
        let chicken = |days| {
            Some(Repeated {
                food: "kuře", days
            })
        };
        assert_eq!(variety.repeated, chicken(14));
        // On a half of the days it is not enough, and a snack is no main meal.
        let days = |chicken: usize, meal| {
            let mut items = eaten("Rohlík 86 / Zeleninová polévka 300 / / Chléb 60", 10);
            items.extend((0..chicken).map(|day| item(day, meal, "Kuřecí prsa", 100.0)));
            of_items(&items, 10).repeated
        };
        assert_eq!(days(5, Meal::Lunch), None);
        assert_eq!(days(6, Meal::Dinner), chicken(6));
        assert_eq!(days(10, Meal::MorningSnack), None);
        // Nor is a trace of it.
        let of_grams = |grams| {
            let lunch = |day| item(day, Meal::Lunch, "Kuřecí prsa", grams);
            of_items(&(0..10).map(lunch).collect::<Vec<_>>(), 10).repeated
        };
        assert_eq!((of_grams(14.0), of_grams(15.0)), (None, chicken(10)));
        // Bread for dinner is nothing to talk about.
        assert_eq!(days(0, Meal::Lunch), None);
    }

    #[test]
    fn names_that_tell_nothing_lead_to_no_word() {
        let nameless = of(NAMELESS, 15);
        assert_eq!(nameless.unclear, Some(true));
        assert_eq!(counts(&nameless)[Group::Vegetables as usize], 0);
        assert!(nameless.repeated.is_none());
        assert_eq!(said(nameless), (None, None));
        // Exactly a quarter is still all right.
        let quarter = "Chléb 100 / Kuře 200 / / Menu 100";
        let quarter = of(quarter, 10);
        assert_eq!(quarter.unknown_share, Some(0.25));
        assert_eq!(quarter.unclear, Some(false));
        let more = of("Chléb 100 / Kuře 190 / / Menu 110", 10);
        assert_eq!((more.unknown_share, more.unclear), (Some(0.28), Some(true)));
        let water = of("Voda 300 / Voda 300 / / ", 10).unknown_share;
        assert_eq!(water, Some(1.0));
        assert_eq!(of("", 10).unknown_share, Some(0.0));
    }

    #[test]
    fn only_items_of_whole_days_and_enough_of_them_count() {
        let mut items = eaten(CHICKEN_AND_RICE, 10);
        // A day that is not whole.
        items.push(item(12, Meal::Lunch, "Zelenina", 200.0));
        // On one day a trace, on another one it is enough together.
        items.push(item(1, Meal::Lunch, "Okurka", 14.0));
        items.push(item(2, Meal::Lunch, "Okurka", 14.0));
        items.push(item(2, Meal::Dinner, "Rajče", 1.0));
        let variety = of_items(&items, 10);
        assert_eq!(counts(&variety)[Group::Vegetables as usize], 1);
        assert_eq!(variety.plants, Some(2));
        // A general word is of the group, but it is no plant.
        items.push(item(3, Meal::Lunch, "Zelenina", 100.0));
        let variety = of_items(&items, 10);
        assert_eq!(counts(&variety)[Group::Vegetables as usize], 2);
        assert_eq!(variety.plants, Some(2));
    }

    #[test]
    fn a_portion_serves_a_group_from_all_its_items() {
        let salad = [("Okurka", 8.0), ("Rajče", 7.0), ("Vejce vařené", 10.0)];
        assert!(serves(salad.into_iter(), Group::Vegetables));
        assert!(!serves(salad.into_iter(), Group::Eggs));
        assert!(!serves(salad.into_iter(), Group::Fish));
    }
}
