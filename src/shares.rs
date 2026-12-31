//! What the energy of the food came from.

use serde::Serialize;

use crate::nutrition::Values;

/// Energy in a gram, in kcal, as labels count it: Regulation (EU) No 1169/2011,
/// annex XIV.
const FAT: f64 = 9.0;
const CARBS: f64 = 4.0;
const PROTEIN: f64 = 4.0;

/// In whole per cent, `fat_high` aside together always 100. It is only told:
/// nothing is judged by it.
#[derive(Debug, PartialEq, Serialize)]
pub struct Shares {
    /// Of the likely fat, not of its upper estimate, as the energy is the
    /// likely one too.
    fat: u32,
    /// Of the upper estimate, out of the same energy: the most it may have been.
    fat_high: u32,
    carbs: u32,
    protein: u32,
    /// Fiber, alcohol, and what the estimates do not agree in.
    rest: u32,
}

impl Shares {
    /// `None` without any energy.
    pub fn of(values: &Values) -> Option<Self> {
        let named = [
            values.fat * FAT,
            values.carbs * CARBS,
            values.protein * PROTEIN,
        ];
        // Estimates may say less energy than what is in the food has: all of
        // it together is never more than everything.
        let of_named: f64 = named.iter().sum();
        let all = values.kcal.max(of_named);
        let [fat, carbs, protein] = named;
        let parts = [fat, carbs, protein, all - of_named];
        (all > 0.0).then(|| {
            let [fat, carbs, protein, rest] = in_hundred(parts.map(|part| part / all * 100.0));
            // Of a fat known exactly it is the same number, whichever way it was
            // rounded above.
            let fat_high = if values.fat_high > values.fat {
                let most = (values.fat_high * FAT / all * 100.0).round().min(100.0);
                fat.max(most as u32)
            } else {
                fat
            };
            Self {
                fat,
                fat_high,
                carbs,
                protein,
                rest,
            }
        })
    }
}

/// `parts` of 100 rounded so that they still make 100: up go those that lose
/// the most by rounding down, of the same ones the first.
fn in_hundred(parts: [f64; 4]) -> [u32; 4] {
    let mut whole = parts.map(|part| part as u32);
    let mut order = [0, 1, 2, 3];
    order.sort_by(|a, b| parts[*b].fract().total_cmp(&parts[*a].fract()));
    let missing = 100_u32.saturating_sub(whole.iter().sum());
    for index in order.into_iter().take(missing as usize) {
        whole[index] += 1;
    }
    whole
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shares(kcal: f64, [fat, carbs, protein]: [f64; 3]) -> Option<[u32; 4]> {
        let values = Values {
            kcal,
            fat,
            carbs,
            protein,
            // The upper estimate is no energy that was counted.
            fat_high: fat + 30.0,
            ..Values::default()
        };
        Shares::of(&values).map(|it| [it.fat, it.carbs, it.protein, it.rest])
    }

    #[test]
    fn the_rest_is_fiber_and_alcohol() {
        let usual = shares(2000.0, [50.0, 250.0, 75.0]);
        assert_eq!(usual, Some([23, 50, 15, 12]));
    }

    #[test]
    fn shares_are_never_more_than_everything() {
        // 450 + 1000 + 300 kcal, but only 1000 are written.
        let more = shares(1000.0, [50.0, 250.0, 75.0]);
        assert_eq!(more, Some([26, 57, 17, 0]));
        assert_eq!(shares(0.0, [10.0, 0.0, 0.0]), Some([100, 0, 0, 0]));
    }

    #[test]
    fn rounded_they_still_make_a_hundred() {
        // 22.5, 50, 17.5 and 10 %.
        let halves = shares(1600.0, [40.0, 200.0, 70.0]);
        assert_eq!(halves, Some([23, 50, 17, 10]));
        assert_eq!(in_hundred([33.4, 33.3, 33.3, 0.0]), [34, 33, 33, 0]);
        assert_eq!(in_hundred([24.7, 24.7, 24.7, 25.9]), [25, 25, 24, 26]);
    }

    #[test]
    fn the_upper_estimate_of_the_fat_is_told_too() {
        let of = |kcal, fat, fat_high| {
            let values = Values {
                kcal,
                fat,
                fat_high,
                ..Values::default()
            };
            Shares::of(&values).map(|it| (it.fat, it.fat_high))
        };
        assert_eq!(of(1600.0, 20.0, 64.0), Some((11, 36)));
        assert_eq!(of(1600.0, 20.0, 20.0), Some((11, 11)));
        assert_eq!(of(100.0, 5.0, 50.0), Some((45, 100)));
    }

    #[test]
    fn a_fat_known_exactly_makes_no_range() {
        // 9.6 %, which goes down for the sake of the sum.
        let values = Values {
            kcal: 700.0,
            fat: 8.0,
            fat_high: 8.0,
            carbs: 120.0,
            protein: 50.0,
            ..Values::default()
        };
        let shares = Shares::of(&values).map(|it| (it.fat, it.fat_high));
        assert_eq!(shares, Some((9, 9)));
    }

    #[test]
    fn without_energy_there_is_nothing_to_share() {
        assert_eq!(shares(0.0, [0.0; 3]), None);
    }
}
