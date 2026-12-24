//! What a barcode is: an own food, a product that the server knows, or else
//! Open Food Facts is asked.

use std::collections::VecDeque;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use tokio::time::{Instant, timeout_at};

use crate::barcode::Barcode;
use crate::error::AppError;
use crate::open_food_facts::{OpenFoodFacts, Refusal};
use crate::product::Product;
use crate::store::{Food, SharedStore, Store, StoredProduct};

const DAY: i64 = 24 * 3600;
/// Makers change what they put in and people correct what they typed.
const FRESH: i64 = 30 * DAY;
/// After newer values were asked for in vain, or when the next answer tells
/// which of two is right.
const PAUSE: i64 = DAY;
/// Who scans something known does not wait longer for newer values.
const PATIENCE: Duration = Duration::from_secs(2);
/// A code that nobody knows is not asked about again so soon.
const UNKNOWN: Duration = Duration::from_secs(600);
const MAX_UNKNOWN: usize = 200;

pub struct Lookup {
    store: SharedStore,
    /// Without it nobody outside is asked.
    source: Option<OpenFoodFacts>,
    unknown: Mutex<Unknown>,
}

/// Codes that Open Food Facts did not know, the oldest first.
#[derive(Default)]
struct Unknown(VecDeque<(Barcode, Instant)>);

impl Unknown {
    fn has(&mut self, code: &Barcode, now: Instant) -> bool {
        self.0
            .retain(|(_, since)| now.duration_since(*since) < UNKNOWN);
        self.0.iter().any(|(unknown, _)| unknown == code)
    }

    fn add(&mut self, code: &Barcode, now: Instant) {
        if self.0.len() >= MAX_UNKNOWN {
            self.0.pop_front();
        }
        self.0.push_back((code.clone(), now));
    }
}

#[derive(Debug)]
pub enum Found {
    OwnFood(Food),
    Product(StoredProduct),
}

/// Why nothing was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Miss {
    NotFound,
    Unavailable,
    Busy,
    Disabled,
    /// The shop printed it for this one piece.
    ShopCode,
}

impl From<Refusal> for Miss {
    fn from(refusal: Refusal) -> Self {
        match refusal {
            Refusal::Busy => Self::Busy,
            Refusal::Unavailable => Self::Unavailable,
        }
    }
}

impl Lookup {
    pub fn new(store: SharedStore, source: Option<OpenFoodFacts>) -> Self {
        Self {
            store,
            source,
            unknown: Mutex::default(),
        }
    }

    /// May Open Food Facts be asked at all?
    pub fn is_on(&self) -> bool {
        self.source.is_some()
    }

    /// What is known without asking anybody.
    pub fn known(&self, user: i64, code: &Barcode) -> Result<Option<Found>, AppError> {
        let store = self.store.lock()?;
        if let Some(food) = store.food_by_code(user, code)? {
            return Ok(Some(Found::OwnFood(food)));
        }
        Ok(store.product(code)?.map(Found::Product))
    }

    pub async fn find(
        &self,
        user: i64,
        code: &Barcode,
        now: i64,
    ) -> Result<Result<Found, Miss>, AppError> {
        if code.is_of_one_piece() {
            return Ok(Err(Miss::ShopCode));
        }
        let known = self.known(user, code)?;
        if !is_to_ask(known.as_ref(), now) {
            return Ok(known.ok_or(Miss::NotFound));
        }
        let Some(source) = &self.source else {
            return Ok(known.ok_or(Miss::Disabled));
        };
        match known {
            Some(Found::Product(old)) => self.refresh(source, user, code, old, now).await,
            _ => self.discover(source, user, code, now).await,
        }
    }

    /// Newer values of a known product, or the old ones.
    async fn refresh(
        &self,
        source: &OpenFoodFacts,
        user: i64,
        code: &Barcode,
        old: StoredProduct,
        now: i64,
    ) -> Result<Result<Found, Miss>, AppError> {
        let end = Instant::now() + PATIENCE;
        let turn = timeout_at(end, source.turn(user)).await;
        // Somebody before may have asked for the same.
        if let Some(known) = self.known(user, code)?
            && !is_to_ask(Some(&known), now)
        {
            return Ok(Ok(known));
        }
        let answer = match turn {
            Ok(Ok(turn)) => timeout_at(end, turn.ask(code)).await.ok(),
            _ => None,
        };
        let store = self.store.lock()?;
        // The user may have saved an own food meanwhile.
        if let Some(food) = store.food_by_code(user, code)? {
            return Ok(Ok(Found::OwnFood(food)));
        }
        let new = match answer {
            Some(Ok(Some(new))) => Some(new.after(&old.product)),
            _ => None,
        };
        Ok(Ok(Found::Product(
            match new.filter(|new| !is_worse(new, &old.product)) {
                Some(new) => keep(&store, code, new, now)?,
                None => {
                    store.product_checked(code, now)?;
                    old
                }
            },
        )))
    }

    /// A code that the server does not know.
    async fn discover(
        &self,
        source: &OpenFoodFacts,
        user: i64,
        code: &Barcode,
        now: i64,
    ) -> Result<Result<Found, Miss>, AppError> {
        if self.unknown().has(code, Instant::now()) {
            return Ok(Err(Miss::NotFound));
        }
        let turn = match source.turn(user).await {
            Ok(turn) => turn,
            Err(refusal) => return Ok(Err(refusal.into())),
        };
        // Somebody before may have asked for the same.
        if let Some(known) = self.known(user, code)? {
            return Ok(Ok(known));
        }
        if self.unknown().has(code, Instant::now()) {
            return Ok(Err(Miss::NotFound));
        }
        let answer = turn.ask(code).await;
        if matches!(answer, Ok(None)) {
            self.unknown().add(code, Instant::now());
        }
        let store = self.store.lock()?;
        let product = match answer {
            Ok(Some(product)) => Ok(keep(&store, code, product, now)?),
            Ok(None) => Err(Miss::NotFound),
            Err(refusal) => Err(refusal.into()),
        };
        // The user may have saved an own food meanwhile.
        Ok(match store.food_by_code(user, code)? {
            Some(food) => Ok(Found::OwnFood(food)),
            None => product.map(Found::Product),
        })
    }

    fn unknown(&self) -> MutexGuard<'_, Unknown> {
        // Nothing can be half done in it.
        self.unknown.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn keep(
    store: &Store,
    code: &Barcode,
    product: Product,
    now: i64,
) -> Result<StoredProduct, AppError> {
    store.atomically(|store| store.keep_product(code, &product, now))?;
    Ok(StoredProduct {
        product,
        fetched: now,
        checked: now,
    })
}

/// Is what is known not enough? A clock that was set back makes nothing old.
fn is_to_ask(known: Option<&Found>, now: i64) -> bool {
    match known {
        None => true,
        Some(Found::OwnFood(_)) => false,
        Some(Found::Product(known)) => {
            let was_asked_since = known.checked != known.fetched;
            if known.product.is_to_judge() {
                return !was_asked_since || now - known.checked >= PAUSE;
            }
            let fresh = if known.product.is_to_confirm() {
                PAUSE
            } else {
                FRESH
            };
            now - known.fetched >= fresh && now - known.checked >= PAUSE
        }
    }
}

/// Somebody deleted values that were there, and nothing spoke against them.
fn is_worse(new: &Product, old: &Product) -> bool {
    old.is_believable() && new.missing().len() > old.missing().len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_codes_are_remembered_for_a_while_and_not_all() {
        let code = |number: u32| {
            let digits = format!("859{number:09}");
            let mut codes = (0..10).filter_map(|check| format!("{digits}{check}").parse().ok());
            codes.next().expect("one check digit is right")
        };
        let mut unknown = Unknown::default();
        let now = Instant::now();
        assert!(!unknown.has(&code(1), now));
        unknown.add(&code(1), now);
        assert!(unknown.has(&code(1), now + UNKNOWN / 2));
        assert!(!unknown.has(&code(1), now + UNKNOWN));
        for number in 0..=MAX_UNKNOWN as u32 {
            unknown.add(&code(number), now);
        }
        assert_eq!(unknown.0.len(), MAX_UNKNOWN);
        assert!(!unknown.has(&code(0), now) && unknown.has(&code(1), now));
    }
}
