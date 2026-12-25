//! What the answers of Claude cost. The only place with prices: when they
//! change, or a model is added, it is here.
//!
//! From <https://platform.claude.com/docs/en/about-claude/pricing>, read on 25
//! December 2026. The app asks for no cache, no batches, no fast mode and no
//! region, so none of their other prices are here. What was written to a cache
//! anyway would cost as one for 5 minutes, 1.25 of the input.
//!
//! It is an estimate: what is really paid is in the Claude Console.

/// Whole millionths of a dollar: money is never a fraction of a computer.
pub type MicroDollars = i64;

/// What one model read and wrote for one answer.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Tokens {
    pub input: i64,
    pub cache_written: i64,
    pub cache_read: i64,
    pub output: i64,
}

impl Tokens {
    /// All that the model has read.
    pub fn prompt(self) -> i64 {
        self.input
            .saturating_add(self.cache_written)
            .saturating_add(self.cache_read)
    }
}

/// An answer as it is paid. With a fallback more models may have worked on it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paid {
    /// The one that answered; maybe another than was asked.
    pub model: String,
    /// Of all the models together.
    pub tokens: Tokens,
    /// `None` when nobody knows what one of them costs.
    pub cost: Option<MicroDollars>,
}

impl std::ops::Add for Tokens {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self {
            input: self.input.saturating_add(other.input),
            cache_written: self.cache_written.saturating_add(other.cache_written),
            cache_read: self.cache_read.saturating_add(other.cache_read),
            output: self.output.saturating_add(other.output),
        }
    }
}

/// Micro-dollars for a million tokens.
struct Rates {
    input: i64,
    cache_written: i64,
    cache_read: i64,
    output: i64,
}

const MILLION: i64 = 1_000_000;
/// With a longer prompt Haiku 5.5 costs five times as much, all of it.
const LONG_PROMPT: i64 = 100_000;

/// `None` for a model that is not in the list.
fn rates(model: &str, prompt: i64) -> Option<Rates> {
    // In thousandths of a dollar for a million tokens: input, written to the
    // cache, read from it, output.
    let (input, cache_written, cache_read, output) = match model {
        "claude-haiku-5-5" if prompt > LONG_PROMPT => (500, 625, 50, 2_500),
        "claude-haiku-5-5" => (100, 125, 10, 500),
        "claude-haiku-4-5" => (1_000, 1_250, 100, 5_000),
        "claude-sonnet-5-6" | "claude-sonnet-5-5" => (2_000, 2_500, 100, 10_000),
        "claude-sonnet-5" => (2_000, 2_500, 200, 10_000),
        "claude-sonnet-4-6" => (3_000, 3_750, 300, 15_000),
        "claude-opus-5-6" | "claude-opus-5-5" => (4_000, 5_000, 200, 20_000),
        "claude-opus-5" | "claude-opus-4-8" | "claude-opus-4-7" | "claude-opus-4-6"
        | "claude-opus-4-5" => (5_000, 6_250, 500, 25_000),
        "claude-fable-5-2" => (8_000, 10_000, 200, 40_000),
        "claude-fable-5-1" => (10_000, 12_500, 250, 50_000),
        "claude-fable-5" => (10_000, 12_500, 1_000, 50_000),
        _ => return None,
    };
    let [input, cache_written, cache_read, output] =
        [input, cache_written, cache_read, output].map(|thousandths| thousandths * 1_000);
    Some(Rates {
        input,
        cache_written,
        cache_read,
        output,
    })
}

/// Older models have the day of their release behind the name.
fn without_date(model: &str) -> &str {
    match model.rsplit_once('-') {
        Some((name, date)) if date.len() == 8 && date.bytes().all(|b| b.is_ascii_digit()) => name,
        _ => model,
    }
}

/// `None` when nobody knows what the model costs.
pub fn price(model: &str, tokens: Tokens) -> Option<MicroDollars> {
    let rates = rates(without_date(model), tokens.prompt())?;
    let parts = [
        (tokens.input, rates.input),
        (tokens.cache_written, rates.cache_written),
        (tokens.cache_read, rates.cache_read),
        (tokens.output, rates.output),
    ];
    // Rounded once, the half up.
    let whole = parts.into_iter().fold(0_i64, |sum, (tokens, rate)| {
        sum.saturating_add(tokens.max(0).saturating_mul(rate))
    });
    Some(whole.saturating_add(MILLION / 2) / MILLION)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tokens(input: i64, output: i64) -> Tokens {
        Tokens {
            input,
            output,
            ..Tokens::default()
        }
    }

    #[test]
    fn prices_are_those_of_the_list() {
        let million = tokens(MILLION, MILLION);
        for (model, dollars) in [
            ("claude-sonnet-5-6", 12),
            ("claude-sonnet-5", 12),
            ("claude-opus-5-6", 24),
            ("claude-opus-4-8", 30),
            ("claude-haiku-4-5-20251001", 6),
            ("claude-fable-5-2", 48),
        ] {
            assert_eq!(price(model, million), Some(dollars * MILLION), "{model}");
        }
        // A usual meal: a tenth of a cent.
        assert_eq!(price("claude-haiku-5-5", tokens(4_000, 1_200)), Some(1_000));
        let cached = Tokens {
            input: 1_000,
            cache_written: 2_000,
            cache_read: 10_000,
            output: 100,
        };
        let parts = 2_000 + 5_000 + 1_000 + 1_000;
        assert_eq!(price("claude-sonnet-5-6", cached), Some(parts));
    }

    #[test]
    fn a_long_prompt_of_haiku_costs_more() {
        let haiku = |input| price("claude-haiku-5-5", tokens(input, 1_000));
        assert_eq!(haiku(100_000), Some(10_000 + 500));
        assert_eq!(haiku(100_001), Some(50_001 + 2_500));
        // What comes from a cache counts too.
        let cached = Tokens {
            cache_read: 100_000,
            ..tokens(1, 0)
        };
        assert_eq!(price("claude-haiku-5-5", cached), Some(5_001));
        let sonnet = price("claude-sonnet-5-6", tokens(100_001, 0));
        assert_eq!(sonnet, Some(200_002));
    }

    #[test]
    fn an_unknown_model_has_no_price() {
        for model in ["", "fake", "claude-haiku-6", "claude-haiku", "20251001"] {
            assert_eq!(price(model, tokens(1, 1)), None, "{model}");
        }
    }

    #[test]
    fn a_part_of_a_millionth_is_rounded() {
        let haiku = |input| price("claude-haiku-5-5", tokens(input, 0));
        assert_eq!([0, 4, 5, 14, 15].map(haiku), [0, 0, 1, 1, 2].map(Some));
        assert_eq!(haiku(-5), Some(0));
        assert!(price("claude-opus-5", tokens(i64::MAX, i64::MAX)).is_some());
    }
}
