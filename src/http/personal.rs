//! The profile, weights and own foods.

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::{Extension, Json};
use jiff::civil::Date;
use serde::Deserialize;
use serde_json::{Value, json};

use super::{Answer, App, Body, Me, Period, Shared};
use crate::allowance::Allowance;
use crate::error::AppError;
use crate::keeping;
use crate::need::{self, Need};
use crate::profile::{Profile, Weighed};
use crate::store::{Correction, Food, Known, NewFood, Store, Weight};
use crate::trend::{self, Trend};

/// The present weight, `None` when nobody knows it.
fn lately(store: &Store, user: i64, today: Date) -> Result<Option<Weighed>, AppError> {
    let trend = trend::weight_on(store, user, today)?;
    let last = trend::last_weight(store, user, today)?;
    Ok(trend.zip(last).map(|(trend, last)| Weighed { trend, last }))
}

pub(super) fn show_profile(app: &App, user: i64) -> Answer<Value> {
    let today = app.today();
    let store = app.store.lock()?;
    let (revision, profile) = store.profile(user)?;
    let weight = store.weight_on(user, today)?;
    Ok(Json(json!({
        "revision": revision,
        "profile": profile,
        "weight_kg": weight,
        "may_lose": profile.may_lose(lately(&store, user, today)?),
        "target": Allowance::new(&store, user, today)?.target,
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
    let (user, today) = (me.account.id, app.today());
    app.store.lock()?.atomically(|store| {
        let old = store.profile_at(user, change.revision)?;
        let weight = trend::weight_on(store, user, today)?;
        let lately = lately(store, user, today)?;
        change.profile.check_change(&old, weight, lately, today)?;
        store.set_profile(user, change.revision, &change.profile)?;
        if old.activity.is_some() && change.profile.activity != old.activity {
            need::activity_changed(store, user, today)?;
        }
        if change.profile.goal != old.goal {
            keeping::goal_changed(store, user, &change.profile, today)?;
        }
        Ok(())
    })?;
    show_profile(&app, user)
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

pub async fn weight_trend(
    State(app): Shared,
    Extension(me): Me,
    Query(period): Query<Period>,
) -> Answer<Trend> {
    let Period { from, to } = period.checked()?;
    let store = app.store.lock()?;
    let trend = trend::trend(&store, me.account.id, from, to, app.today())?;
    Ok(Json(trend))
}

#[derive(Deserialize)]
pub struct Kilograms {
    pub kg: f64,
    /// Also when it looks like a mistake.
    #[serde(default)]
    pub sure: bool,
    #[serde(default)]
    pub known: Known,
}

pub async fn set_weight(
    State(app): Shared,
    Extension(me): Me,
    Path(date): Path<Date>,
    Body(weight): Body<Kilograms>,
) -> Result<StatusCode, AppError> {
    weigh(&app, me.account.id, date, &weight)?;
    Ok(StatusCode::NO_CONTENT)
}

/// Stores the weight of a day, or says why not. `false` when the day has that
/// one already.
pub(super) fn weigh(
    app: &App,
    user: i64,
    date: Date,
    weight: &Kilograms,
) -> Result<bool, AppError> {
    app.store.lock()?.atomically(|store| {
        let doubt = trend::doubt(store, user, date, weight.kg)?;
        let written = store.set_weight(user, date, weight.kg, weight.known)?;
        match doubt.filter(|_| written && !weight.sure) {
            // An error takes the weight back.
            Some(message) => Err(AppError::Doubt {
                code: "unusual_weight",
                message,
            }),
            None => Ok(written),
        }
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Removal {
    #[serde(default)]
    pub(super) known: Known,
}

pub async fn remove_weight(
    State(app): Shared,
    Extension(me): Me,
    Path(date): Path<Date>,
    removal: Option<Body<Removal>>,
) -> Result<StatusCode, AppError> {
    let known = removal.map_or(Known::Untold, |Body(removal)| removal.known);
    app.store
        .lock()?
        .atomically(|store| store.remove_weight(me.account.id, date, known))?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn foods(State(app): Shared, Extension(me): Me) -> Answer<Vec<Food>> {
    Ok(Json(app.store.lock()?.foods(me.account.id)?))
}

pub async fn add_food(
    State(app): Shared,
    Extension(me): Me,
    Body(new): Body<NewFood>,
) -> Answer<Food> {
    let store = app.store.lock()?;
    let food = store.atomically(|store| store.add_food(me.account.id, &new))?;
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
    let store = app.store.lock()?;
    let food = store
        .atomically(|store| store.change_food(me.account.id, id, change.revision, &change.food))?;
    Ok(Json(food))
}

pub async fn remove_food(
    State(app): Shared,
    Extension(me): Me,
    Path(id): Path<i64>,
) -> Result<StatusCode, AppError> {
    app.store.lock()?.remove_food(me.account.id, id)?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn corrections(State(app): Shared, Extension(me): Me) -> Answer<Vec<Correction>> {
    Ok(Json(app.store.lock()?.corrections(me.account.id)?))
}

pub async fn remove_correction(
    State(app): Shared,
    Extension(me): Me,
    Path(id): Path<i64>,
) -> Result<StatusCode, AppError> {
    app.store.lock()?.remove_correction(me.account.id, id)?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn energy(State(app): Shared, Extension(me): Me) -> Answer<Need> {
    let store = app.store.lock()?;
    Ok(Json(need::need(&store, me.account.id, app.today())?))
}

#[derive(Deserialize)]
pub struct Accepted {
    /// Of the profile.
    revision: i64,
    kcal: f64,
}

pub async fn accept_energy(
    State(app): Shared,
    Extension(me): Me,
    Body(Accepted { revision, kcal }): Body<Accepted>,
) -> Answer<Value> {
    let (user, today) = (me.account.id, app.today());
    app.store
        .lock()?
        .atomically(|store| need::accept(store, user, revision, kcal, today))?;
    show_profile(&app, user)
}

pub async fn refuse_energy(State(app): Shared, Extension(me): Me) -> Result<StatusCode, AppError> {
    need::refuse(&*app.store.lock()?, me.account.id, app.today())?;
    Ok(StatusCode::NO_CONTENT)
}
