//! What an answer cost, from the numbers that come with it.

use anthropic::types::beta::messages::{
    BetaContentBlock, BetaIterationsUsageItem, BetaMessage, BetaRefusalCategory, BetaStopDetails,
    BetaStopReason,
};

use crate::price::{MicroDollars, Paid, Tokens, price};

/// The work of one model on an answer.
struct Attempt<'a> {
    model: &'a str,
    tokens: Tokens,
    is_billed: bool,
}

impl Attempt<'_> {
    fn cost(&self) -> Option<MicroDollars> {
        if self.is_billed {
            price(self.model, self.tokens)
        } else {
            Some(0)
        }
    }
}

/// A refusal reports its tokens whether they are billed or not. One in the
/// middle of an answer is, and one before it in all categories but these:
/// <https://platform.claude.com/docs/en/build-with-claude/refusals-and-fallback/pricing>,
/// read on 25 December 2026.
fn is_refusal_billed(category: Option<&BetaRefusalCategory>, tokens: Tokens) -> bool {
    let is_free = matches!(
        category.map(BetaRefusalCategory::as_str),
        None | Some("cyber" | "cryptanalysis" | "general_harms")
    );
    tokens.output > 0 || !is_free
}

/// The one whose answer came. The numbers of the message are only about it.
fn last_attempt(message: &BetaMessage) -> Attempt<'_> {
    let usage = &message.usage;
    let tokens = Tokens {
        input: usage.input_tokens,
        cache_written: usage.cache_creation_input_tokens.unwrap_or(0),
        cache_read: usage.cache_read_input_tokens.unwrap_or(0),
        output: usage.output_tokens,
    };
    let category = match &message.stop_details {
        Some(BetaStopDetails::Refusal(details)) => details.category.as_ref(),
        _ => None,
    };
    let is_refused = message.stop_reason == Some(BetaStopReason::Refusal);
    Attempt {
        model: message.model.as_str(),
        tokens,
        is_billed: !is_refused || is_refusal_billed(category, tokens),
    }
}

/// Those that declined before a fallback answered.
fn declined(message: &BetaMessage) -> impl Iterator<Item = Attempt<'_>> {
    let iterations = message.usage.iterations.as_deref().unwrap_or_default();
    // Without a fallback the only one is the answer itself.
    let has_fallback = iterations
        .iter()
        .any(|one| matches!(one, BetaIterationsUsageItem::FallbackMessage(_)));
    let mut switches = message.content.iter().filter_map(|block| match block {
        BetaContentBlock::Fallback(switch) => Some(switch),
        _ => None,
    });
    let attempts = iterations.iter().filter_map(move |one| match one {
        BetaIterationsUsageItem::Message(one) if has_fallback => Some(one),
        _ => None,
    });
    attempts.map(move |one| {
        let switch = switches.next();
        let tokens = Tokens {
            input: one.input_tokens,
            cache_written: one.cache_creation_input_tokens,
            cache_read: one.cache_read_input_tokens,
            output: one.output_tokens,
        };
        let model = one
            .model
            .as_ref()
            .or(switch.map(|switch| &switch.from.model));
        let category = switch.and_then(|switch| switch.trigger.category.as_ref());
        Attempt {
            // One without a name has no price either.
            model: model.map_or("", |model| model.as_str()),
            tokens,
            is_billed: is_refusal_billed(category, tokens),
        }
    })
}

pub fn paid(message: &BetaMessage) -> Paid {
    let last = last_attempt(message);
    let first = Paid {
        model: last.model.to_owned(),
        tokens: last.tokens,
        cost: last.cost(),
    };
    declined(message).fold(first, |paid, attempt| Paid {
        tokens: paid.tokens + attempt.tokens,
        cost: paid
            .cost
            .zip(attempt.cost())
            .map(|(one, another)| one.saturating_add(another)),
        ..paid
    })
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    /// With 1000 tokens there and 100 back.
    fn message(change: impl FnOnce(&mut Value)) -> Paid {
        let mut answer = json!({
            "id": "msg_test", "type": "message", "role": "assistant", "model": "claude-sonnet-5-6",
            "content": [{ "type": "text", "text": "{}" }],
            "stop_reason": "end_turn", "stop_sequence": null, "stop_details": null,
            "usage": { "input_tokens": 1000, "output_tokens": 100 },
        });
        change(&mut answer);
        paid(&serde_json::from_value(answer).expect("a message"))
    }

    const SONNET: i64 = 2_000 + 1_000;

    #[test]
    fn an_answer_costs_what_its_model_read_and_wrote() {
        let usual = message(|_| {});
        assert_eq!(usual.model, "claude-sonnet-5-6");
        assert_eq!(usual.cost, Some(SONNET));
        let one = json!([{ "type": "message", "model": "claude-sonnet-5-6",
                           "input_tokens": 1000, "output_tokens": 100 }]);
        let again = message(|answer| answer["usage"]["iterations"] = one);
        assert_eq!(again, usual, "the only attempt is not there twice");
        let cached = message(|answer| {
            answer["usage"]["cache_creation_input_tokens"] = 400.into();
            answer["usage"]["cache_read_input_tokens"] = 5000.into();
        });
        assert_eq!(cached.cost, Some(SONNET + 1_000 + 500));
        assert_eq!(cached.tokens.cache_read, 5000);
        let unknown = message(|answer| answer["model"] = "claude-new-7".into());
        assert_eq!((unknown.cost, unknown.tokens.input), (None, 1000));
    }

    #[test]
    fn a_refusal_is_paid_in_some_categories_and_in_the_middle() {
        let refused = |category: Value, output: i64| {
            let paid = message(|answer| {
                answer["stop_reason"] = "refusal".into();
                answer["stop_details"] =
                    json!({ "type": "refusal", "category": category, "explanation": null });
                answer["usage"]["output_tokens"] = output.into();
            });
            assert_eq!(paid.tokens.input, 1000);
            paid.cost
        };
        for free in [json!("cyber"), json!("general_harms"), Value::Null] {
            assert_eq!(refused(free.clone(), 0), Some(0), "{free}");
            assert_eq!(refused(free.clone(), 100), Some(SONNET), "{free}");
        }
        assert_eq!(refused(json!("bio"), 0), Some(2_000));
        assert_eq!(refused(json!("a new one"), 0), Some(2_000));
    }

    #[test]
    fn a_fallback_adds_what_the_declined_one_cost() {
        let fallen = |category: &str, output: i64, from: &str| {
            message(|answer| {
                answer["model"] = "claude-sonnet-5".into();
                answer["content"] = json!([
                    { "type": "fallback", "from": { "model": from },
                      "to": { "model": "claude-sonnet-5" },
                      "trigger": { "type": "refusal", "category": category } },
                    { "type": "text", "text": "{}" },
                ]);
                answer["usage"]["iterations"] = json!([
                    { "type": "message", "model": from, "input_tokens": 1000, "output_tokens": output },
                    { "type": "fallback_message", "model": "claude-sonnet-5",
                      "input_tokens": 1000, "output_tokens": 100 },
                ]);
            })
        };
        let free = fallen("cyber", 0, "claude-sonnet-5-6");
        assert_eq!(free.model, "claude-sonnet-5", "the one that answered");
        assert_eq!((free.cost, free.tokens.input), (Some(SONNET), 2000));
        let middle = fallen("cyber", 50, "claude-opus-5-6");
        assert_eq!(middle.cost, Some(SONNET + 4_000 + 1_000));
        let paid = fallen("frontier_llm", 0, "claude-sonnet-5-6");
        assert_eq!(paid.cost, Some(SONNET + 2_000));
        assert_eq!(fallen("bio", 0, "claude-new-7").cost, None);
    }
}
