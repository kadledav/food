//! Products found by words, for one who has neither the package nor its
//! barcode. Nothing is stored: which product it is and what it has is only
//! settled by its barcode, once it is chosen.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde::Serialize;
use tokio::time::Instant;

use crate::barcode::Barcode;
use crate::nutrition::Unit;
use crate::open_food_facts::{Credit, Hit, OpenFoodFacts, Refusal, Words};

/// Nobody reads further, other words are quicker.
const MAX_SHOWN: usize = 20;
/// Their index does not change more often.
const FRESH: Duration = Duration::from_secs(24 * 3600);
/// Somebody may be just adding it.
const NOTHING: Duration = Duration::from_secs(600);
const MAX_REMEMBERED: usize = 50;

pub struct ProductSearch {
    /// Without it nobody outside is asked.
    source: Option<Arc<OpenFoodFacts>>,
    known: Mutex<Known>,
}

/// Answers of Open Food Facts, the oldest first.
#[derive(Default)]
struct Known(VecDeque<(Words, Vec<FoundProduct>, Instant)>);

impl Known {
    fn get(&mut self, words: &Words, now: Instant) -> Option<Vec<FoundProduct>> {
        self.0.retain(|(_, products, since)| {
            let lasts = if products.is_empty() { NOTHING } else { FRESH };
            now.duration_since(*since) < lasts
        });
        let found = self.0.iter().find(|(known, ..)| known == words);
        found.map(|(_, products, _)| products.clone())
    }

    fn add(&mut self, words: Words, products: Vec<FoundProduct>, now: Instant) {
        if self.0.len() >= MAX_REMEMBERED {
            self.0.pop_front();
        }
        self.0.push_back((words, products, now));
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum State {
    Found,
    NotFound,
    Unavailable,
    Busy,
    Disabled,
}

#[derive(Debug, Serialize)]
pub struct Search {
    state: State,
    /// What happened and what to do about it.
    message: Option<&'static str>,
    products: Vec<FoundProduct>,
    /// Of all of them.
    credit: Option<Credit>,
}

/// As much of it as is needed to choose.
#[derive(Debug, Clone, Serialize)]
struct FoundProduct {
    code: Barcode,
    /// With the brand.
    name: String,
    quantity: Option<String>,
    unit: Unit,
    per_100: Values,
}

/// What is unknown is `None`.
#[derive(Debug, Clone, Serialize)]
struct Values {
    kcal: Option<f64>,
    fat: Option<f64>,
    fat_high: Option<f64>,
}

impl FoundProduct {
    fn of(hit: Hit) -> Option<Self> {
        let Hit { code, product } = hit;
        Some(Self {
            code,
            name: product.name()?,
            quantity: product.quantity,
            unit: product.unit,
            per_100: Values {
                kcal: product.per_100.kcal,
                fat: product.per_100.fat,
                fat_high: product.per_100.fat_high,
            },
        })
    }
}

impl From<Vec<FoundProduct>> for Search {
    fn from(products: Vec<FoundProduct>) -> Self {
        let is_found = !products.is_empty();
        let (state, message) = if is_found {
            (State::Found, None)
        } else {
            let message = "Takový výrobek Open Food Facts nezná. Zkus méně slov, háčky a čárky, \
                           nebo načti kód z obalu.";
            (State::NotFound, Some(message))
        };
        Self {
            state,
            message,
            products,
            credit: is_found.then(Credit::of_all),
        }
    }
}

impl Search {
    fn without(state: State, message: &'static str) -> Self {
        Self {
            state,
            message: Some(message),
            products: Vec::new(),
            credit: None,
        }
    }
}

impl From<Refusal> for Search {
    fn from(refusal: Refusal) -> Self {
        match refusal {
            Refusal::Busy => Self::without(
                State::Busy,
                "Hledání v Open Food Facts je teď moc. Zkus to za minutu, nebo načti kód z obalu.",
            ),
            Refusal::Unavailable => Self::without(
                State::Unavailable,
                "Open Food Facts teď neodpovídá. Zkus to za chvíli, nebo načti kód z obalu.",
            ),
        }
    }
}

impl ProductSearch {
    pub fn new(source: Option<Arc<OpenFoodFacts>>) -> Self {
        Self {
            source,
            known: Mutex::default(),
        }
    }

    /// May Open Food Facts be asked at all?
    pub fn is_on(&self) -> bool {
        self.source.is_some()
    }

    pub async fn find(&self, user: i64, words: Words) -> Search {
        let Some(source) = &self.source else {
            let message = "Hledání v Open Food Facts je na serveru vypnuté.";
            return Search::without(State::Disabled, message);
        };
        match self.found(source, user, words).await {
            Ok(products) => products.into(),
            Err(refusal) => refusal.into(),
        }
    }

    async fn found(
        &self,
        source: &OpenFoodFacts,
        user: i64,
        words: Words,
    ) -> Result<Vec<FoundProduct>, Refusal> {
        if let Some(products) = self.known().get(&words, Instant::now()) {
            return Ok(products);
        }
        let turn = source.search_turn(user).await?;
        // Whoever was before may have looked for the same.
        if let Some(products) = self.known().get(&words, Instant::now()) {
            return Ok(products);
        }
        let hits = turn.ask(&words).await?;
        let products = hits.into_iter().filter_map(FoundProduct::of);
        let products: Vec<_> = products.take(MAX_SHOWN).collect();
        self.known().add(words, products.clone(), Instant::now());
        Ok(products)
    }

    /// Whoever died with it left whole answers there.
    fn known(&self) -> MutexGuard<'_, Known> {
        self.known.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(text: &str) -> Words {
        Words::typed(text).expect("words")
    }

    fn some() -> Vec<FoundProduct> {
        let product = FoundProduct {
            code: "8590000000015".parse().expect("a code"),
            name: "Bílý jogurt".to_owned(),
            quantity: None,
            unit: Unit::G,
            per_100: Values {
                kcal: None,
                fat: None,
                fat_high: None,
            },
        };
        vec![product]
    }

    #[tokio::test]
    async fn answers_are_known_for_a_while() {
        let mut known = Known::default();
        let now = Instant::now();
        known.add(words("jogurt"), some(), now);
        known.add(words("nic"), Vec::new(), now);
        assert!(known.get(&words(" JOGURT "), now).is_some());
        assert!(known.get(&words("nic"), now + NOTHING / 2).is_some());
        assert!(known.get(&words("níc"), now).is_none(), "other words");
        assert!(known.get(&words("nic"), now + NOTHING).is_none());
        assert!(known.get(&words("jogurt"), now + NOTHING).is_some());
        assert!(known.get(&words("jogurt"), now + FRESH).is_none());
    }

    #[tokio::test]
    async fn only_some_answers_are_kept() {
        let mut known = Known::default();
        let now = Instant::now();
        for number in 0..=MAX_REMEMBERED {
            known.add(words(&format!("jogurt {number}00")), some(), now);
        }
        assert_eq!(known.0.len(), MAX_REMEMBERED);
        assert!(known.get(&words("jogurt 000"), now).is_none());
        assert!(known.get(&words("jogurt 100"), now).is_some());
    }
}
