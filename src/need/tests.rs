use super::*;
use crate::dice::Dice;
use crate::target::{Activity, Pace};
use crate::told::Told;

const START: Date = Date::constant(2026, 1, 1);
/// Rests on about 1500 kcal and needs 2080 at 80 kg.
const LOSES: &str = r#"{"height_cm":168,"birth_year":1981,"sex":"female","activity":"light",
    "goal":"lose"}"#;

fn day(number: i32) -> Date {
    START.saturating_add(number.days())
}

fn profile(text: &str) -> Profile {
    serde_json::from_str(text).expect("a profile")
}

fn written(number: i32, kcal: f64) -> DayValues {
    DayValues {
        date: day(number),
        values: Values {
            kcal,
            ..Values::default()
        },
        missing: 0,
        known: true,
        told: Told::default(),
        main_meals: 3,
    }
}

fn weighed(number: i32, kg: f64) -> Weight {
    Weight {
        date: day(number),
        kg: (kg * 10.0).round() / 10.0,
    }
}

/// Eight weeks of the same food and a steady weight or change of it.
fn weeks(kcal: f64, kg: f64, per_week: f64) -> Evidence {
    let days: Vec<_> = (0..56).map(|n| written(n, kcal)).collect();
    let weights = (0..56).map(|n| weighed(n, kg + per_week * f64::from(n) / 7.0));
    Evidence::new(&days, &weights.collect::<Vec<_>>(), day(56), 0.0)
}

/// Under this a day has far too little; the summary shows none.
fn low_for(profile: &Profile, kg: f64) -> Little {
    let usual = profile.usual_need(Some(kg), day(56)).expect("a need");
    Little {
        under: (usual * 2.0 / 3.0).max(800.0).round(),
        in_summary: false,
    }
}

/// How much more is proposed, for `kg` on the last day.
fn step(evidence: &Evidence, profile: &Profile, kg: f64) -> Result<f64, Code> {
    let low = low_for(profile, kg);
    propose(evidence, profile, Some(kg), low, day(56)).map(|p| p.kcal - p.present)
}

#[test]
fn a_clear_signal_moves_the_target_by_a_step() {
    let loses = profile(LOSES);
    // Eats what the target says and gains: needs less than thought.
    assert_eq!(step(&weeks(1800.0, 79.0, 0.1), &loses, 79.8), Ok(-150.0));
    assert_eq!(step(&weeks(1800.0, 84.0, -0.9), &loses, 77.0), Ok(150.0));
    assert_eq!(
        step(&weeks(1800.0, 80.0, -0.25), &loses, 79.0),
        Err(Code::Fits)
    );
}

#[test]
fn what_is_shown_is_what_accepting_gives() {
    let mut loses = profile(LOSES);
    for (kcal, per_week) in [(1700.0, 0.0), (1800.0, -0.9), (2310.0, -0.6)] {
        let shown = propose(
            &weeks(kcal, 80.0, per_week),
            &loses,
            Some(80.3),
            low_for(&loses, 80.3),
            day(56),
        );
        let shown = shown.expect("a proposal");
        loses.set_energy(Some(80.3), day(56), shown.kcal);
        let target = loses.target(Some(80.3), day(56)).expect("a target");
        assert_eq!(target.kcal, shown.kcal);
    }
}

#[test]
fn less_is_proposed_only_to_who_can_take_it() {
    let gains = weeks(1800.0, 80.0, 0.1);
    assert!(step(&gains, &profile(LOSES), 81.0).is_ok());
    // Nobody lives on less than the body takes at rest.
    let nothing = weeks(1500.0, 80.0, 0.1);
    assert_eq!(step(&nothing, &profile(LOSES), 81.0), Err(Code::NotLess));
    // Falls faster than wanted although so little is written.
    let falls = weeks(1300.0, 80.0, -0.4);
    assert_eq!(step(&falls, &profile(LOSES), 78.5), Err(Code::NotLess));
    // Written energy that is far too little: something is missing in it.
    let little = weeks(1000.0, 80.0, 0.0);
    assert_eq!(step(&little, &profile(LOSES), 80.0), Err(Code::NotLess));
    // The young, and near the lowest healthy weight, which is 52.2 kg.
    let young = LOSES.replace("1981", "2010").replace("lose", "keep");
    assert_eq!(step(&gains, &profile(&young), 81.0), Err(Code::NotLess));
    let keeps = LOSES.replace("lose", "keep");
    let light = weeks(1400.0, 53.0, 0.2);
    assert_eq!(step(&light, &profile(&keeps), 54.0), Err(Code::NotLess));
    // Who wants to gain and does not gets never less.
    let gain = LOSES.replace("lose", "gain");
    let stands = weeks(1450.0, 58.0, 0.0);
    assert_eq!(step(&stands, &profile(&gain), 58.0), Err(Code::NotLess));
}

#[test]
fn weights_count_only_with_the_diary() {
    let weights: Vec<_> = (0..42).map(|n| weighed(n, 80.0 + f64::from(n))).collect();
    let days = |numbers: &mut dyn Iterator<Item = i32>| -> Vec<_> {
        numbers.map(|n| written(n, 1800.0)).collect()
    };
    let data = |days: &[DayValues]| Evidence::new(days, &weights, day(42), 0.0).data;
    let whole = data(&days(&mut (0..42)));
    assert_eq!((whole.days, whole.complete, whole.weights), (41, 41, 42));
    // The diary ended three weeks ago.
    assert_eq!(data(&days(&mut (0..21))).complete, 0);
    // Only what is after a holiday of a week, with the weight after its end.
    let after = data(&days(&mut (0..14).chain(22..40)));
    assert_eq!((after.days, after.complete, after.weights), (18, 18, 19));
    // Some days without a diary are no gap.
    let holes = days(&mut (0..42).filter(|n| n % 7 < 5));
    assert!(Evidence::new(&holes, &weights, day(42), 0.0).is_enough());
    let half = days(&mut (0..42).filter(|n| n % 2 == 0));
    assert!(!Evidence::new(&half, &weights, day(42), 0.0).is_enough());
}

#[test]
fn what_was_eaten_before_the_first_weighing_explains_nothing() {
    // Three weeks of plenty without a scale, then both a diet and a scale.
    let mut days: Vec<_> = (0..21).map(|n| written(n, 2700.0)).collect();
    days.extend((21..56).map(|n| written(n, 1800.0)));
    let weights: Vec<_> = (21..56)
        .map(|n| weighed(n, 80.0 - 0.036 * f64::from(n - 21)))
        .collect();
    let evidence = Evidence::new(&days, &weights, day(56), 0.0);
    assert_eq!((evidence.eaten, evidence.data.complete), (1800.0, 34));
    assert_eq!(step(&evidence, &profile(LOSES), 78.8), Err(Code::NotSure));
}

/// Eight weeks of a diary, `kcal` of each day, and of a weight.
fn decided(
    kcal: impl Fn(i32) -> f64,
    (kg, per_week): (f64, f64),
    profile: &Profile,
) -> Result<Proposal, Code> {
    let days: Vec<_> = (0..56).map(|n| written(n, kcal(n))).collect();
    let weights = (0..56).map(|n| weighed(n, kg + per_week * f64::from(n) / 7.0));
    let weights: Vec<_> = weights.collect();
    let kg = kg + per_week * 8.0;
    let low = low_for(profile, kg);
    decide(&days, &weights, profile, Some(kg), low, day(56)).1
}

#[test]
fn small_days_never_lead_to_less() {
    let loses = profile(LOSES);
    // Enough for a lower target: eats 1650 kcal and stays or loses slowly.
    for per_week in [0.0, -0.05] {
        let usual = |_| 1650.0;
        let less = decided(usual, (80.0, per_week), &loses).expect("a proposal");
        assert!(less.kcal < less.present, "{less:?}");
        // The same with a row of small days, now or some weeks ago.
        for row in [51..56, 48..51, 20..25, 3..6] {
            let few = |n| if row.contains(&n) { 600.0 } else { 1650.0 };
            let found = decided(few, (80.0, per_week), &loses);
            assert_eq!(found, Err(Code::NotLess), "{row:?}");
        }
    }
    // Small days here and there make no row, but it is only they what makes
    // the need look small.
    let holes = |n| if n % 4 == 0 { 700.0 } else { 2000.0 };
    let keeps = profile(&LOSES.replace("lose", "keep"));
    let days: Vec<_> = (0..56).map(|n| written(n, holes(n))).collect();
    let all = Evidence {
        eaten: days.iter().map(|day| day.values.kcal).sum::<f64>() / 56.0,
        ..weeks(2000.0, 80.0, 0.05)
    };
    assert_eq!(step(&all, &keeps, 80.0), Ok(-150.0));
    let found = decided(holes, (80.0, 0.05), &keeps);
    assert_eq!(found, Err(Code::NotLess));
    // Where less follows from the other days too, they say how much.
    let some = |n| if n % 14 == 0 { 700.0 } else { 1700.0 };
    let less = decided(some, (80.0, 0.0), &loses).expect("a proposal");
    assert_eq!((less.eaten, less.need), (1700.0, 1700.0));
    // More is proposed whatever the days were like.
    let falls = |n| if (40..45).contains(&n) { 900.0 } else { 1800.0 };
    let more = decided(falls, (85.0, -0.9), &loses).expect("a proposal");
    assert!(more.kcal > more.present, "{more:?}");
    // They count then: the need is not made higher by leaving them out.
    assert!(more.eaten < 1_750.0);
}

#[test]
fn the_numbers_of_a_proposal_agree() {
    let mut dice = Dice::new(5);
    let mut seen = std::collections::BTreeMap::new();
    for _ in 0..4000 {
        let goal = ["lose", "keep", "gain"][dice.below(3)];
        let kg = 50.0 + 45.0 * dice.share();
        let mut person = profile(&LOSES.replace("lose", goal));
        person.pace = [Pace::Quarter, Pace::Half][dice.below(2)];
        person.activity = Some([Activity::Sedentary, Activity::Light][dice.below(2)]);
        person.adjustment_kcal = 400.0 * (dice.share() - 0.5);
        person.target_weight_kg = (dice.below(2) == 0).then_some(kg + dice.share() - 0.5);
        let evidence = Evidence {
            eaten: (1200.0 + 1300.0 * dice.share()).round(),
            stored: 1000.0 * (dice.share() - 0.5),
            error: 50.0 * dice.share(),
            ..weeks(1800.0, 80.0, 0.0)
        };
        let low = low_for(&person, kg);
        let Ok(found) = propose(&evidence, &person, Some(kg), low, day(56)) else {
            continue;
        };
        let body = person.body(Some(kg), day(56)).expect("a body");
        let told = format!("{found:?} {person:?} {kg}");
        let by_the_need = found.need + body.wanted_change();
        if found.bound == Some(Bound::TooLittle) {
            assert!(found.kcal > by_the_need - 11.0, "{told}");
        }
        if found.bound.is_none() || found.bound == Some(Bound::TargetWeight) {
            assert!((found.kcal - by_the_need).abs() <= 11.0, "{told}");
        }
        // A step goes the right way and stops before the end.
        assert_eq!(found.bound == Some(Bound::Step), found.kcal != found.wanted);
        let (way, whole) = (found.kcal - found.present, found.wanted - found.present);
        assert!(way * whole > 0.0 && way.abs() <= whole.abs(), "{told}");
        if found.kcal < found.present {
            assert!(found.kcal >= body.least_lower_target(), "{told}");
            assert!(found.need >= body.energy(0.0).least - 5.0, "{told}");
        }
        *seen.entry(format!("{:?}", found.bound)).or_insert(0) += 1;
    }
    for bound in [
        "None",
        "Some(Step)",
        "Some(Resting)",
        "Some(TargetWeight)",
        "Some(TooLittle)",
    ] {
        assert!(
            seen.get(bound).is_some_and(|count| *count > 5),
            "{bound}: {seen:?}"
        );
    }
}

/// How the diary of a simulated person differs from what was eaten.
#[derive(Debug, Clone, Copy)]
enum Holes {
    Never,
    /// So many of 100 days have less than a half.
    Days(usize),
    /// Five days in a row every six weeks.
    Rows,
}

/// A simulated person after 240 days.
struct Lived {
    accepted: usize,
    /// How many of them were lower.
    less: usize,
    /// On how many days less would have been proposed with all days counted
    /// alike and no regard to rows of small ones.
    less_by_all: usize,
    target: f64,
    right: f64,
}

/// Were there so many small days in the last finished week that its summary
/// says to eat more?
fn in_summary(days: &[DayValues], today: Date, little: f64) -> bool {
    let monday = today.saturating_sub(i32::from(today.weekday().to_monday_zero_offset()).days());
    let week = monday.saturating_sub(7.days())..monday;
    let low = days
        .iter()
        .filter(|day| week.contains(&day.date) && day.values.kcal < little);
    low.count() >= 3
}

/// Eats what the target says for 240 days, needs `factor` of the usual need
/// and accepts whatever is proposed.
fn live(seed: u64, factor: f64, weigh_every: i32, holes: Holes) -> Lived {
    let mut dice = Dice::new(seed);
    let mut profile = profile(LOSES);
    let (mut days, mut weights) = (Vec::new(), Vec::new());
    let (mut kg, mut water, mut accepted) = (85.0, 0.0, 0);
    let (mut from, mut quiet) = (0, 0);
    let (mut less, mut less_by_all) = (0, 0);
    for n in 0..240 {
        // The weight jumps by 0.6 kg for water that stays for some days.
        water = 0.8 * water + 0.36 * dice.normal();
        if n % weigh_every == 0 {
            weights.push(weighed(n, kg + water));
        }
        if n >= quiet {
            let first = from.max(n - DAYS);
            let since = weights.partition_point(|weight| weight.date < day(first));
            let (days, weights) = (&days[first as usize..], &weights[since..]);
            let mut low = low_for(&profile, kg);
            low.in_summary = in_summary(days, day(n), low.under);
            let all = Evidence::new(days, weights, day(n), 0.0);
            let by_all = propose(&all, &profile, Some(kg), low, day(n));
            less_by_all += usize::from(by_all.is_ok_and(|p| p.kcal < p.present));
            if let Ok(proposal) = decide(days, weights, &profile, Some(kg), low, day(n)).1 {
                let is_less = proposal.kcal < proposal.present;
                assert!(!(is_less && low.is_told(days, day(first))));
                less += usize::from(is_less);
                profile.set_energy(Some(kg), day(n), proposal.kcal);
                accepted += 1;
                (from, quiet) = (n, n + PAUSE);
            }
        }
        let target = profile.target(Some(kg), day(n)).expect("a target").kcal;
        let eaten = target + 200.0 * dice.normal();
        let is_hole = match holes {
            Holes::Never => false,
            Holes::Days(of_100) => dice.below(100) < of_100,
            Holes::Rows => n % 42 >= 37,
        };
        days.push(written(n, if is_hole { 0.4 * eaten } else { eaten }));
        let need = profile.usual_need(Some(kg), day(n)).expect("a need") * factor;
        kg += (eaten - need) / KCAL_PER_KG;
    }
    let target = |profile: &Profile| profile.target(Some(kg), day(240)).expect("a target").kcal;
    let need = profile.usual_need(Some(kg), day(240)).expect("a need");
    let right = profile
        .body(Some(kg), day(240))
        .expect("a body")
        .energy(need * factor);
    Lived {
        accepted,
        less,
        less_by_all,
        target: target(&profile),
        right: right.kcal,
    }
}

#[test]
fn a_right_target_is_left_alone() {
    for every in [1, 3, 7] {
        let count: usize = (1..=60)
            .map(|seed| live(seed, 1.0, every, Holes::Never).accepted)
            .sum();
        assert!(count <= 60, "{count} proposals in 60 diaries");
    }
}

#[test]
fn a_wrong_target_gets_right() {
    for factor in [0.88, 1.2] {
        let mut miss: Vec<_> = (1..=40)
            .map(|seed| live(seed, factor, 1, Holes::Never))
            .map(|lived| (lived.target - lived.right).abs())
            .collect();
        miss.sort_by(f64::total_cmp);
        assert!(miss[20] <= 120.0, "{factor}: {miss:?}");
    }
}

#[test]
fn holes_in_a_diary_take_no_food_away() {
    // The share of people who were ever proposed less: 13, 5, 0 and 0 %. With
    // all days counted alike it was 13, 62, 88 and 62 %.
    for (holes, most) in [
        (Holes::Never, 0.2),
        (Holes::Days(10), 0.1),
        (Holes::Days(25), 0.05),
        (Holes::Rows, 0.05),
    ] {
        let lives: Vec<_> = (1..=60).map(|seed| live(seed, 1.0, 1, holes)).collect();
        let share = |is: fn(&Lived) -> bool| {
            lives.iter().filter(|lived| is(lived)).count() as f64 / lives.len() as f64
        };
        let (less, by_all) = (share(|one| one.less > 0), share(|one| one.less_by_all > 0));
        assert!(
            less <= most,
            "{holes:?}: {less}, with all days alike {by_all}"
        );
    }
}

/// What is said after `span` days to people who need `factor` of the usual
/// need and eat what the target says: how often it is `Fits`, `NotSure` and a
/// proposal of more.
fn said(factor: f64, span: usize) -> [f64; 3] {
    const PEOPLE: u64 = 200;
    let person = profile(LOSES);
    let target = person.target(Some(80.0), day(0)).expect("a target").kcal;
    let need = person.usual_need(Some(80.0), day(0)).expect("a need") * factor;
    let mut counts = [0; 3];
    for seed in 1..=PEOPLE {
        let mut dice = Dice::new(seed);
        let (mut days, mut weights) = (Vec::new(), Vec::new());
        let (mut kg, mut water) = (80.0, 0.0);
        for n in 0..span as i32 {
            water = 0.8 * water + 0.36 * dice.normal();
            weights.push(weighed(n, kg + water));
            let eaten = target + 200.0 * dice.normal();
            days.push(written(n, eaten));
            kg += (eaten - need) / KCAL_PER_KG;
        }
        weights.push(weighed(span as i32, kg + water));
        let low = low_for(&person, 80.0);
        match decide(&days, &weights, &person, Some(80.0), low, day(span as i32)).1 {
            Err(Code::Fits) => counts[0] += 1,
            Err(Code::NotSure) => counts[1] += 1,
            Ok(more) if more.kcal > more.present => counts[2] += 1,
            _ => {}
        }
    }
    counts.map(|count| f64::from(count) / PEOPLE as f64)
}

/// In % after so many days, `Fits` / a proposal of more; the rest is nearly
/// all `NotSure`:
///
/// | The right target is higher by | 28 days | 42 days | 56 days |
/// |---|---|---|---|
/// | 0 kcal | 0 / 1 | 20 / 1 | 54 / 1 |
/// | 200 kcal | 0 / 3 | 11 / 9 | 22 / 17 |
/// | 400 kcal | 0 / 10 | 4 / 43 | 1 / 70 |
/// | 600 kcal | 0 / 18 | 0 / 77 | 0 / 100 |
#[test]
fn a_target_fits_only_when_it_is_known() {
    // The right target is as many kcal above the present one.
    for (factor, above) in [(1.0, 0), (1.1, 200), (1.2, 400), (1.3, 600)] {
        let found = [28, 42, 56].map(|span| said(factor, span));
        let [fits, _, more] = found[2];
        match above {
            0 => assert!(fits > 0.45 && more < 0.05),
            200 => assert!(fits < 0.3),
            _ => assert!(fits < 0.03 && more > 0.6),
        }
        assert!(found[0][0] < 0.02, "too early to tell");
        assert!(above < 400 || found[1][0] < 0.06);
    }
}

#[test]
fn nothing_less_is_proposed_next_to_small_days_in_the_summary() {
    let loses = profile(LOSES);
    // The 56 days end on Wednesday the 25th; the last week is that from the
    // 16th to the 22nd. Three small days in it, none next to another.
    let kcal = |n: i32| {
        if [47, 49, 51].contains(&n) {
            1300.0
        } else {
            1650.0
        }
    };
    let days: Vec<_> = (0..56).map(|n| written(n, kcal(n))).collect();
    let weights: Vec<_> = (0..56).map(|n| weighed(n, 80.0)).collect();
    let mut low = low_for(&loses, 80.0);
    let decided = |low| decide(&days, &weights, &loses, Some(80.0), low, day(56)).1;
    assert!(!was_low(&days, day(0), low.under), "no row of them");
    assert!(decided(low).is_ok_and(|less| less.kcal < less.present));
    low.in_summary = in_summary(&days, day(56), low.under);
    assert!(low.in_summary);
    assert_eq!(decided(low), Err(Code::NotLess));
}

#[test]
fn a_lower_target_keeps_away_from_too_little() {
    // Needs about 2950 kcal by the profile, so far too little is much.
    let mut loses = profile(&LOSES.replace("light", "very_high"));
    loses.pace = Pace::Half;
    let kg = 88.6;
    let low = low_for(&loses, kg);
    let least = loses.body(Some(kg), day(56)).expect("a body");
    let least = least.least_lower_target();
    assert!((1950.0..1980.0).contains(&low.under), "{low:?}");
    let by = |target: f64| {
        let mut person = loses.clone();
        person.set_energy(Some(kg), day(56), target);
        // Eats to the target and does not lose at all.
        let evidence = weeks(target, kg, 0.0);
        propose(&evidence, &person, Some(kg), low, day(56))
    };
    let whole = by(2500.0).expect("a proposal");
    assert_eq!((whole.kcal, whole.bound), (2350.0, Some(Bound::Step)));
    assert_eq!(whole.wanted, least);
    let smaller = by(least + 60.0).expect("a proposal");
    assert_eq!(
        (smaller.kcal, smaller.bound),
        (least, Some(Bound::TooLittle))
    );
    assert_eq!(by(least + 40.0), Err(Code::NotLess));
    assert_eq!(by(least - 60.0), Err(Code::NotLess));
}

#[test]
fn who_keeps_to_a_lower_target_is_not_told_to_eat_more() {
    // Two weeks of days around the lowest target that is ever proposed.
    let told = |target: f64, under: f64| {
        let mut dice = Dice::new(7);
        let people = 2000;
        let warned = (0..people).filter(|_| {
            let days: Vec<_> = (0..14)
                .map(|n| written(n, target + 200.0 * dice.normal()))
                .collect();
            was_low(&days, day(0), under)
        });
        warned.count() as f64 / f64::from(people)
    };
    let person = profile(LOSES);
    for kg in [65.0, 80.0, 110.0] {
        let under = low_for(&person, kg).under;
        let body = person.body(Some(kg), day(56)).expect("a body");
        let share = told(body.least_lower_target(), under);
        assert!(share < 0.07, "{kg}: {share}");
        assert!(told(under * 1.03, under) > 0.3);
    }
}

#[test]
fn a_target_held_above_too_little_is_judged_by_the_need() {
    // At half a kilogram a week the target would be 1720 kcal.
    let mut loses = profile(&LOSES.replace("light", "moderate"));
    loses.pace = Pace::Half;
    let target = loses.target(Some(80.0), day(56)).expect("a target");
    assert_eq!(
        (target.kcal, target.bounds.kcal),
        (1740.0, Some(Bound::TooLittle))
    );
    let by = |per_week| step(&weeks(1740.0, 80.0, per_week), &loses, 80.0);
    // Loses as the usual need says, or needs more.
    assert_eq!(by(-0.48), Err(Code::Fits));
    assert_eq!(by(-0.8), Ok(150.0));
    // Needs less than thought, but the target stays where it is.
    assert_eq!(by(0.0), Err(Code::NotLess));
    let told = decided(|_| 1740.0, (80.0, 0.0), &loses).expect_err("no proposal");
    assert!(matches!(told, Code::Lowest(Lowest { still: true, .. })));
}

/// Rests on 1131 kcal and needs 1753 at 67.3 kg. The lowest target is 1350.
const HELD: &str = r#"{"height_cm":155,"birth_year":1956,"sex":"female","activity":"moderate",
    "goal":"lose","pace":0.5}"#;

#[test]
fn a_target_that_cannot_go_lower_is_not_said_to_fit() {
    let held = profile(HELD);
    let target = held.target(Some(67.3), day(56)).expect("a target");
    assert_eq!(target.kcal, 1350.0);
    let lowest = |still, doubt| {
        Err(Code::Lowest(Lowest {
            still,
            doubt,
            may_lose: true,
        }))
    };
    let by = |kcal: f64, per_week| decided(|_| kcal, (67.3, per_week), &held);
    // The weight stands still, or goes up a little, on what is the target.
    for kcal in [1300.0, 1400.0, 1480.0] {
        assert_eq!(by(kcal, 0.0), lowest(true, false), "{kcal}");
    }
    assert_eq!(by(1350.0, 0.05), lowest(true, false));
    // Loses, only slower than wanted: 250 kcal a day.
    assert_eq!(by(1350.0, -0.23), Err(Code::Fits));
    // Nobody lives on so little.
    assert_eq!(by(1190.0, 0.0), Err(Code::NotLess));
    // Small days may be the cause as well.
    let holes = |n| if n % 5 == 0 { 700.0 } else { 1550.0 };
    assert_eq!(decided(holes, (67.3, 0.0), &held), lowest(true, true));
    let row = |n| {
        if (30..34).contains(&n) {
            1100.0
        } else {
            1420.0
        }
    };
    assert_eq!(decided(row, (67.3, 0.0), &held), lowest(true, true));
}

#[test]
fn a_target_that_is_not_held_still_fits() {
    // Loses 0.25 kg a week on 1740 kcal, as it should.
    let fits = decided(|_| 1740.0, (82.0, -0.25), &profile(LOSES));
    assert_eq!(fits, Err(Code::Fits));
    // Keeps the weight, and that is what is wanted: also at a low need.
    let keeps = HELD.replace("lose", "keep");
    let fits = decided(|_| 1750.0, (67.3, 0.0), &profile(&keeps));
    assert_eq!(fits, Err(Code::Fits));
    let reached = HELD.replace("\"pace\"", "\"target_weight_kg\":68,\"pace\"");
    let fits = decided(|_| 1750.0, (67.3, 0.0), &profile(&reached));
    assert_eq!(fits, Err(Code::Fits));
}

#[test]
fn the_lowest_target_is_told_in_plain_words() {
    let words = |still, doubt, may_lose| {
        let lowest = Lowest {
            still,
            doubt,
            may_lose,
        };
        lowest.message()
    };
    assert_eq!(
        words(true, false, true),
        "Níž už cíl jít nemůže, jídla by bylo málo. Při současném pohybu se váha nejspíš skoro \
         nezmění, pomůže spíš víc pohybu než míň jídla. Zkontroluj i velikost porcí v zápisech."
    );
    assert_eq!(
        words(false, false, true),
        "Níž už cíl jít nemůže, jídla by bylo málo. Hubnutí proto půjde pomaleji, pomůže spíš \
         víc pohybu než míň jídla. Zkontroluj i velikost porcí v zápisech."
    );
    assert_eq!(
        words(true, true, true),
        "Buď v zápisech něco chybí, nebo už cíl níž jít nemůže a pomůže spíš víc pohybu než míň \
         jídla."
    );
    // Near the lowest healthy weight nobody is led on.
    assert!((0..4).all(|n| !words(n % 2 == 0, n > 1, false).contains("pomůže")));
}
