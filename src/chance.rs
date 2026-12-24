//! Could it be only chance? An exact test of counts, for a few of them that
//! are looked at together.

/// Draws of one kind: of `all`, `marked` are marked and `drawn` were drawn.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Draws {
    pub all: u32,
    pub marked: u32,
    pub drawn: u32,
}

/// Logarithms of factorials, to have the big ones only once.
pub struct Chance {
    logs: Vec<f64>,
}

impl Chance {
    /// For draws of at most `most`.
    pub fn up_to(most: u32) -> Self {
        let mut log = 0.0;
        let logs = (1..=most).map(|n| {
            log += f64::from(n).ln();
            log
        });
        Self {
            logs: std::iter::once(0.0).chain(logs).collect(),
        }
    }

    fn ways(&self, all: u32, chosen: u32) -> f64 {
        let log = |n: u32| self.logs[n as usize];
        log(all) - log(chosen) - log(all - chosen)
    }

    /// How likely `marked` of the drawn ones are marked by chance.
    fn exactly(&self, draws: Draws, marked: u32) -> f64 {
        let Draws {
            all,
            marked: of_marked,
            drawn,
        } = draws;
        let others = all - of_marked;
        if marked > of_marked.min(drawn) || drawn - marked > others {
            return 0.0;
        }
        let ways = self.ways(of_marked, marked) + self.ways(others, drawn - marked);
        (ways - self.ways(all, drawn)).exp()
    }

    /// How likely at least `marked` of all the drawn ones, each kind drawn on
    /// its own, are marked by chance.
    pub fn at_least(&self, marked: u32, kinds: &[Draws]) -> f64 {
        // How likely is each number of marked ones in the kinds so far?
        let mut sums = vec![1.0];
        for draws in kinds {
            let most = draws.marked.min(draws.drawn);
            let mut next = vec![0.0; sums.len() + most as usize];
            for more in 0..=most {
                let likely = self.exactly(*draws, more);
                for (sum, before) in next[more as usize..].iter_mut().zip(&sums) {
                    *sum += before * likely;
                }
            }
            sums = next;
        }
        sums.iter().skip(marked as usize).sum::<f64>().min(1.0)
    }

    /// The least that `at_least` can be for these draws.
    pub fn least(&self, kinds: &[Draws]) -> f64 {
        let most = kinds.iter().map(|draws| draws.marked.min(draws.drawn));
        self.at_least(most.sum(), kinds)
    }
}

/// How unlikely each of several things has to be, so that chance gets any of
/// them with at most the likelihood `level` (Bonferroni). What could never be
/// so unlikely does not count (Tarone 1990). `least` are from `Chance::least`.
pub fn level_of_each(level: f64, least: &[f64]) -> f64 {
    let able = |count: usize| {
        let of_each = level / count as f64;
        least.iter().filter(|least| **least <= of_each).count()
    };
    let count = (1..=least.len()).find(|count| able(*count) <= *count);
    level / count.unwrap_or(1) as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    const LUNCHES: Draws = Draws {
        all: 10,
        marked: 3,
        drawn: 4,
    };

    #[test]
    fn counts_as_fisher_did() {
        let chance = Chance::up_to(100);
        let near = |a: f64, b: f64| assert!((a - b).abs() < 1e-9, "{a} {b}");
        near(chance.at_least(0, &[LUNCHES]), 1.0);
        // Four of ten: all three marked ones in 7 of 210 ways.
        near(chance.at_least(3, &[LUNCHES]), 7.0 / 210.0);
        near(chance.least(&[LUNCHES]), 7.0 / 210.0);
        near(chance.at_least(2, &[LUNCHES]), 70.0 / 210.0);
        // Two kinds are drawn on their own.
        near(
            chance.at_least(6, &[LUNCHES, LUNCHES]),
            (1.0f64 / 30.0).powi(2),
        );
        let daily = Draws {
            all: 90,
            marked: 9,
            drawn: 90,
        };
        near(chance.at_least(9, &[daily]), 1.0);
        near(chance.at_least(1, &[]), 0.0);
    }

    #[test]
    fn more_things_need_more_proof() {
        assert_eq!(level_of_each(0.05, &[]), 0.05);
        assert_eq!(level_of_each(0.05, &[0.0; 10]), 0.005);
        // Eaten once: it can never be told from chance.
        let rare = [&[0.0; 2][..], &[0.5; 100]].concat();
        assert_eq!(level_of_each(0.05, &rare), 0.025);
    }
}
