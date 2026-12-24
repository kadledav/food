//! Products found by words. The words come in the body: addresses of requests
//! get written down on the way.

use axum::extract::State;
use axum::{Extension, Json};
use serde::Deserialize;

use super::{Answer, Body, Me, Shared};
use crate::error::AppError;
use crate::open_food_facts::Words;
use crate::product_search::Search;
use crate::text::fits;

const MAX_TYPED: usize = 80;

#[derive(Deserialize)]
pub struct Typed {
    text: String,
}

pub async fn search(
    State(app): Shared,
    Extension(me): Me,
    Body(Typed { text }): Body<Typed>,
) -> Answer<Search> {
    if !fits(&text, MAX_TYPED) {
        let message = format!("Hledat jde nejvýš {MAX_TYPED} znaků.");
        return Err(AppError::Invalid(message));
    }
    let words = Words::typed(&text)
        .ok_or_else(|| AppError::invalid("Napiš aspoň jedno slovo, třeba značku."))?;
    Ok(Json(app.search.find(me.account.id, words).await))
}
