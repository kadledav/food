//! What a barcode is: an own food, a product that the server knows, or else
//! Open Food Facts is asked.

use crate::barcode::Barcode;
use crate::error::AppError;
use crate::open_food_facts::{OpenFoodFacts, Refusal};
use crate::product::Product;
use crate::store::{Food, SharedStore, StoredProduct};

const DAY: i64 = 24 * 3600;
/// Makers change what they put in and people correct what they typed.
const FRESH: i64 = 30 * DAY;
/// After newer values were asked for in vain.
const PAUSE: i64 = DAY;

pub struct Lookup {
    store: SharedStore,
    /// Without it nobody outside is asked.
    source: Option<OpenFoodFacts>,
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
        Self { store, source }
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
        let Some(source) = self
            .source
            .as_ref()
            .filter(|_| is_to_ask(known.as_ref(), now))
        else {
            return Ok(known.ok_or(Miss::Disabled));
        };
        let turn = match source.turn().await {
            Ok(turn) => turn,
            Err(refusal) => return Ok(known.ok_or(refusal.into())),
        };
        // Somebody before may have asked for the same.
        let known = self.known(user, code)?;
        if !is_to_ask(known.as_ref(), now) {
            return Ok(known.ok_or(Miss::NotFound));
        }
        let answer = turn.ask(code).await;
        let store = self.store.lock()?;
        let Some(Found::Product(old)) = known else {
            return Ok(match answer {
                Ok(Some(product)) => {
                    store.atomically(|store| store.keep_product(code, &product, now))?;
                    Ok(Found::Product(StoredProduct {
                        product,
                        fetched: now,
                        checked: now,
                    }))
                }
                Ok(None) => Err(Miss::NotFound),
                Err(refusal) => Err(refusal.into()),
            });
        };
        Ok(Ok(Found::Product(match answer {
            Ok(Some(product)) if !is_worse(&product, &old.product) => {
                store.atomically(|store| store.keep_product(code, &product, now))?;
                StoredProduct {
                    product,
                    fetched: now,
                    checked: now,
                }
            }
            _ => {
                store.product_checked(code, now)?;
                old
            }
        })))
    }
}

/// Is what is known not enough? A clock that was set back makes nothing old.
fn is_to_ask(known: Option<&Found>, now: i64) -> bool {
    match known {
        None => true,
        Some(Found::OwnFood(_)) => false,
        Some(Found::Product(known)) => now - known.fetched >= FRESH && now - known.checked >= PAUSE,
    }
}

/// Somebody deleted values that were there.
fn is_worse(new: &Product, old: &Product) -> bool {
    new.missing().len() > old.missing().len()
}
