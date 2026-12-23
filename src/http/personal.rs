//! The profile, weights and own foods.

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::{Extension, Json};
use jiff::civil::Date;
use serde::Deserialize;
use serde_json::{Value, json};

use super::{Answer, App, Body, Me, Period, Shared};
use crate::error::AppError;
use crate::nutrition::RawValues;
use crate::profile::Profile;
use crate::store::{Food, Weight};

fn show_profile(app: &App, user: i64) -> Answer<Value> {
    let today = app.today();
    let store = app.store.lock()?;
    let (revision, profile) = store.profile(user)?;
    let weight = store.weight_on(user, today)?;
    Ok(Json(json!({
        "revision": revision,
        "profile": profile,
        "weight_kg": weight,
        "target": profile.target(weight, today),
    })))
}

pub async fn profile(State(app): Shared, Extension(me): Me) -> Answer<Value> {
    show_profile(&app, me.account.id)
}

#[derive(Deserialize)]
pub struct ProfileChange {
    revision: i64,
    profile: Profile,
}

pub async fn set_profile(
    State(app): Shared,
    Extension(me): Me,
    Body(change): Body<ProfileChange>,
) -> Answer<Value> {
    app.store
        .lock()?
        .set_profile(me.account.id, change.revision, &change.profile)?;
    show_profile(&app, me.account.id)
}

pub async fn weights(
    State(app): Shared,
    Extension(me): Me,
    Query(period): Query<Period>,
) -> Answer<Vec<Weight>> {
    let store = app.store.lock()?;
    Ok(Json(store.weights(
        me.account.id,
        period.from,
        period.to,
    )?))
}

#[derive(Deserialize)]
pub struct Kilograms {
    kg: f64,
}

pub async fn set_weight(
    State(app): Shared,
    Extension(me): Me,
    Path(date): Path<Date>,
    Body(weight): Body<Kilograms>,
) -> Result<StatusCode, AppError> {
    app.store
        .lock()?
        .set_weight(me.account.id, date, weight.kg)?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn remove_weight(
    State(app): Shared,
    Extension(me): Me,
    Path(date): Path<Date>,
) -> Result<StatusCode, AppError> {
    app.store.lock()?.remove_weight(me.account.id, date)?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn foods(State(app): Shared, Extension(me): Me) -> Answer<Vec<Food>> {
    Ok(Json(app.store.lock()?.foods(me.account.id)?))
}

#[derive(Deserialize)]
pub struct NewFood {
    name: String,
    per_100: RawValues,
}

pub async fn add_food(
    State(app): Shared,
    Extension(me): Me,
    Body(new): Body<NewFood>,
) -> Answer<Food> {
    let store = app.store.lock()?;
    let food = store.atomically(|store| store.add_food(me.account.id, &new.name, &new.per_100))?;
    Ok(Json(food))
}

#[derive(Deserialize)]
pub struct FoodChange {
    revision: i64,
    #[serde(flatten)]
    food: NewFood,
}

pub async fn change_food(
    State(app): Shared,
    Extension(me): Me,
    Path(id): Path<i64>,
    Body(change): Body<FoodChange>,
) -> Answer<Food> {
    let NewFood { name, per_100 } = &change.food;
    let store = app.store.lock()?;
    Ok(Json(store.change_food(
        me.account.id,
        id,
        change.revision,
        name,
        per_100,
    )?))
}

pub async fn remove_food(
    State(app): Shared,
    Extension(me): Me,
    Path(id): Path<i64>,
) -> Result<StatusCode, AppError> {
    app.store.lock()?.remove_food(me.account.id, id)?;
    Ok(StatusCode::NO_CONTENT)
}
