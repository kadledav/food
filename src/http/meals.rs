//! Own meals and recipes.

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::{Extension, Json};
use serde::Deserialize;

use super::{Answer, Body, Me, Moment, Shared, entries, now};
use crate::error::AppError;
use crate::habits::{self, UsualMeal};
use crate::overview::EntryView;
use crate::recipe::Amount;
use crate::serving::{Repeated, Serving, repeated, serving};
use crate::store::{Content, Helping, NewMeal, OwnMeal, YieldChange};

pub async fn list(State(app): Shared, Extension(me): Me) -> Answer<Vec<UsualMeal>> {
    let store = app.store.lock()?;
    Ok(Json(habits::own_meals(&store, me.account.id, app.today())?))
}

#[derive(Deserialize)]
pub struct Saving {
    key: String,
    #[serde(flatten)]
    meal: NewMeal,
}

pub async fn save(
    State(app): Shared,
    Extension(me): Me,
    Body(new): Body<Saving>,
) -> Answer<OwnMeal> {
    let user = me.account.id;
    let store = app.store.lock()?;
    let meal = store.atomically(|store| store.save_meal(user, &new.key, &new.meal, now()))?;
    Ok(Json(meal))
}

/// Without any of it one portion is asked about, eaten now.
#[derive(Deserialize)]
pub struct Asked {
    portion: Option<f64>,
    grams: Option<f64>,
}

pub async fn before_eating(
    State(app): Shared,
    Extension(me): Me,
    Path(id): Path<i64>,
    Query(moment): Query<Moment>,
    Query(asked): Query<Asked>,
) -> Answer<Serving> {
    let when = moment.when(&app.now())?;
    let amount = Amount::new(asked.portion, asked.grams).map_err(AppError::Invalid)?;
    let store = app.store.lock()?;
    Ok(Json(serving(&store, me.account.id, id, amount, when)?))
}

/// The same about a meal of the diary.
pub async fn before_repeating(
    State(app): Shared,
    Extension(me): Me,
    Path(id): Path<i64>,
    Query(moment): Query<Moment>,
) -> Answer<Repeated> {
    let when = moment.when(&app.now())?;
    let store = app.store.lock()?;
    Ok(Json(repeated(&store, me.account.id, id, when)?))
}

#[derive(Deserialize)]
pub struct MealChange {
    revision: i64,
    #[serde(flatten)]
    content: Content,
    #[serde(flatten)]
    food: YieldChange,
}

pub async fn change(
    State(app): Shared,
    Extension(me): Me,
    Path(id): Path<i64>,
    Body(new): Body<MealChange>,
) -> Answer<OwnMeal> {
    let user = me.account.id;
    let store = app.store.lock()?;
    let meal = store
        .atomically(|store| store.change_meal(user, id, new.revision, &new.content, &new.food))?;
    Ok(Json(meal))
}

pub async fn remove(
    State(app): Shared,
    Extension(me): Me,
    Path(id): Path<i64>,
) -> Result<StatusCode, AppError> {
    app.store.lock()?.remove_meal(me.account.id, id)?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct Eating {
    key: String,
    #[serde(flatten)]
    moment: Moment,
    #[serde(flatten)]
    helping: Helping,
}

pub async fn eat(
    State(app): Shared,
    Extension(me): Me,
    Path(id): Path<i64>,
    Body(eating): Body<Eating>,
) -> Answer<EntryView> {
    let user = me.account.id;
    let when = eating.moment.when(&app.now())?;
    entries::changed(&app, user, |store| {
        store.eat_meal(user, id, &eating.key, when, &eating.helping, now())
    })
}
