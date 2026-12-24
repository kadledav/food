//! Own meals.

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::{Extension, Json};
use serde::Deserialize;

use super::{Answer, Body, Me, Moment, Shared, entries, now};
use crate::error::AppError;
use crate::habits::{self, UsualMeal};
use crate::overview::EntryView;
use crate::store::{Content, OwnMeal};

pub async fn list(State(app): Shared, Extension(me): Me) -> Answer<Vec<UsualMeal>> {
    let store = app.store.lock()?;
    Ok(Json(habits::own_meals(&store, me.account.id, app.today())?))
}

#[derive(Deserialize)]
pub struct Saving {
    key: String,
    entry_id: i64,
    title: Option<String>,
}

pub async fn save(
    State(app): Shared,
    Extension(me): Me,
    Body(new): Body<Saving>,
) -> Answer<OwnMeal> {
    let meal = app.store.lock()?.atomically(|store| {
        store.save_meal(
            me.account.id,
            &new.key,
            new.entry_id,
            new.title.as_deref(),
            now(),
        )
    })?;
    Ok(Json(meal))
}

#[derive(Deserialize)]
pub struct MealChange {
    revision: i64,
    #[serde(flatten)]
    content: Content,
}

pub async fn change(
    State(app): Shared,
    Extension(me): Me,
    Path(id): Path<i64>,
    Body(new): Body<MealChange>,
) -> Answer<OwnMeal> {
    let meal = app
        .store
        .lock()?
        .atomically(|store| store.change_meal(me.account.id, id, new.revision, &new.content))?;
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
    portion: Option<f64>,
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
        store.eat_meal(user, id, &eating.key, when, eating.portion, now())
    })
}
