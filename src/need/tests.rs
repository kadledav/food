use super::*;
use crate::dice::Dice;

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
        kinds: 3,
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
    Evidence::new(&days, &weights.collect::<Vec<_>>(), day(56))
}

/// How much more is proposed, for `kg` on the last day.
fn step(evidence: &Evidence, profile: &Profile, kg: f64) -> Result<f64, Code> {
    let usual = profile.usual_need(Some(kg), day(56)).expect("a need");
    let low = (usual * 2.0 / 3.0).max(800.0);
    propose(evidence, profile, Some(kg), low, day(56)).map(|p| p.kcal - p.present)
}

#[test]
fn a_clear_signal_moves_the_target_by_a_step() {
    let loses = profile(LOSES);
    // Eats what the target says and gains: needs less than thought.
    assert_eq!(step(&weeks(1800.0, 79.0, 0.3), &loses, 81.0), Ok(-150.0));
    assert_eq!(step(&weeks(1800.0, 84.0, -0.9), &loses, 77.0), Ok(150.0));
    assert_eq!(
        step(&weeks(1800.0, 80.0, -0.25), &loses, 79.0),
        Err(Code::Fits)
    );
}

#[test]
fn what_is_shown_is_what_accepting_gives() {
    let mut loses = profile(LOSES);
    for (kcal, per_week) in [(1800.0, 0.3), (1800.0, -0.9), (2310.0, -0.6)] {
        let shown = propose(
            &weeks(kcal, 80.0, per_week),
            &loses,
            Some(80.3),
            1300.0,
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
    let gains = weeks(1800.0, 80.0, 0.3);
    assert!(step(&gains, &profile(LOSES), 81.0).is_ok());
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
    let data = |days: &[DayValues]| Evidence::new(days, &weights, day(42)).data;
    let whole = data(&days(&mut (0..42)));
    assert_eq!((whole.days, whole.complete, whole.weights), (41, 41, 42));
    // The diary ended three weeks ago.
    assert_eq!(data(&days(&mut (0..21))).complete, 0);
    // Only what is after a holiday of a week, with the weight after its end.
    let after = data(&days(&mut (0..14).chain(22..40)));
    assert_eq!((after.days, after.complete, after.weights), (18, 18, 19));
    // Some days without a diary are no gap.
    let holes = days(&mut (0..42).filter(|n| n % 7 < 5));
    assert!(Evidence::new(&holes, &weights, day(42)).is_enough());
    let half = days(&mut (0..42).filter(|n| n % 2 == 0));
    assert!(!Evidence::new(&half, &weights, day(42)).is_enough());
}

#[test]
fn what_was_eaten_before_the_first_weighing_explains_nothing() {
    // Three weeks of plenty without a scale, then both a diet and a scale.
    let mut days: Vec<_> = (0..21).map(|n| written(n, 2700.0)).collect();
    days.extend((21..56).map(|n| written(n, 1800.0)));
    let weights: Vec<_> = (21..56)
        .map(|n| weighed(n, 80.0 - 0.036 * f64::from(n - 21)))
        .collect();
    let evidence = Evidence::new(&days, &weights, day(56));
    assert_eq!((evidence.eaten, evidence.data.complete), (1800.0, 34));
    assert_eq!(step(&evidence, &profile(LOSES), 78.8), Err(Code::Fits));
}

/// Eats what the target says for 240 days, needs `factor` of the usual need
/// and accepts whatever is proposed. Returns how often, the last target and
/// the target that would be right.
fn live(seed: u64, factor: f64, weigh_every: i32) -> (usize, f64, f64) {
    let mut dice = Dice::new(seed);
    let mut profile = profile(LOSES);
    let (mut days, mut weights) = (Vec::new(), Vec::new());
    let (mut kg, mut water, mut accepted) = (85.0, 0.0, 0);
    let (mut from, mut quiet) = (0, 0);
    for n in 0..240 {
        // The weight jumps by 0.6 kg for water that stays for some days.
        water = 0.8 * water + 0.36 * dice.normal();
        if n % weigh_every == 0 {
            weights.push(weighed(n, kg + water));
        }
        if n >= quiet {
            let first = from.max(n - DAYS);
            let since = weights.partition_point(|weight| weight.date < day(first));
            let evidence = Evidence::new(&days[first as usize..], &weights[since..], day(n));
            if let Ok(proposal) = propose(&evidence, &profile, Some(kg), 1300.0, day(n)) {
                profile.set_energy(Some(kg), day(n), proposal.kcal);
                accepted += 1;
                (from, quiet) = (n, n + PAUSE);
            }
        }
        let target = profile.target(Some(kg), day(n)).expect("a target").kcal;
        let eaten = target + 200.0 * dice.normal();
        days.push(written(n, eaten));
        let need = profile.usual_need(Some(kg), day(n)).expect("a need") * factor;
        kg += (eaten - need) / KCAL_PER_KG;
    }
    let target = |profile: &Profile| profile.target(Some(kg), day(240)).expect("a target").kcal;
    let need = profile.usual_need(Some(kg), day(240)).expect("a need");
    let right = profile
        .body(Some(kg), day(240))
        .expect("a body")
        .energy(need * factor);
    (accepted, target(&profile), right.kcal)
}

#[test]
fn a_right_target_is_left_alone() {
    for every in [1, 3, 7] {
        let count: usize = (1..=60).map(|seed| live(seed, 1.0, every).0).sum();
        assert!(count <= 60, "{count} proposals in 60 diaries");
    }
}

#[test]
fn a_wrong_target_gets_right() {
    for factor in [0.88, 1.2] {
        let mut miss: Vec<_> = (1..=40)
            .map(|seed| live(seed, factor, 1))
            .map(|(_, target, right)| (target - right).abs())
            .collect();
        miss.sort_by(f64::total_cmp);
        assert!(miss[20] <= 120.0, "{factor}: {miss:?}");
    }
}
