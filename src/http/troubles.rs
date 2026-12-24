//! Troubles after a meal and what repeats before them.

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::{Extension, Json};
use jiff::civil::Date;
use serde::Deserialize;

use super::{Answer, Body, Me, Moment, Period, Shared, now};
use crate::error::AppError;
use crate::meal::Clock;
use crate::patterns::{self, Patterns};
use crate::store::{About, Trouble};

#[derive(Deserialize)]
pub struct Mark {
    key: Option<String>,
    #[serde(flatten)]
    about: About,
}

pub async fn mark(
    State(app): Shared,
    Extension(me): Me,
    Path(entry): Path<i64>,
    Body(Mark { key, about }): Body<Mark>,
) -> Answer<Trouble> {
    let present = app.now();
    let store = app.store.lock()?;
    let trouble = store.atomically(|store| {
        store.mark_entry(me.account.id, entry, key.as_deref(), &about, &present)
    })?;
    Ok(Json(trouble))
}

#[derive(Deserialize)]
pub struct NewTrouble {
    key: String,
    date: Option<Date>,
    time: Option<Clock>,
    #[serde(flatten)]
    about: About,
}

pub async fn add(
    State(app): Shared,
    Extension(me): Me,
    Body(new): Body<NewTrouble>,
) -> Answer<Trouble> {
    let when = Moment {
        date: new.date,
        time: new.time,
        meal: None,
    };
    let when = when.when(&app.now())?;
    let store = app.store.lock()?;
    let trouble = store
        .atomically(|store| store.add_trouble(me.account.id, &new.key, when, &new.about, now()))?;
    Ok(Json(trouble))
}

/// From the latest.
pub async fn list(
    State(app): Shared,
    Extension(me): Me,
    Query(period): Query<Period>,
) -> Answer<Vec<Trouble>> {
    let Period { from, to } = period.checked()?;
    let mut troubles = app.store.lock()?.troubles(me.account.id, from, to)?;
    troubles.reverse();
    Ok(Json(troubles))
}

#[derive(Deserialize)]
pub struct Change {
    revision: i64,
    /// Missing ones stay.
    date: Option<Date>,
    time: Option<Clock>,
    #[serde(flatten)]
    about: About,
}

pub async fn change(
    State(app): Shared,
    Extension(me): Me,
    Path(id): Path<i64>,
    Body(change): Body<Change>,
) -> Answer<Trouble> {
    let (user, present) = (me.account.id, app.now());
    let store = app.store.lock()?;
    let trouble = store.atomically(|store| {
        let stored = store.trouble_at(user, id, change.revision)?;
        // Nothing to check in a time that stays.
        let moves = (change.date, change.time) != (None, None);
        let when = Moment {
            date: Some(change.date.unwrap_or(stored.date)),
            time: Some(change.time.unwrap_or(stored.time)),
            meal: None,
        };
        let moves = moves && stored.entry_id.is_none();
        let when = moves.then(|| when.when(&present)).transpose()?;
        let now = present.datetime();
        store.change_trouble(user, id, change.revision, when, &change.about, now)
    })?;
    Ok(Json(trouble))
}

pub async fn remove(
    State(app): Shared,
    Extension(me): Me,
    Path(id): Path<i64>,
) -> Result<StatusCode, AppError> {
    app.store.lock()?.remove_trouble(me.account.id, id)?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn patterns(
    State(app): Shared,
    Extension(me): Me,
    Query(period): Query<Period>,
) -> Answer<Patterns> {
    let Period { from, to } = period.checked()?;
    let store = app.store.lock()?;
    Ok(Json(patterns::patterns(&store, me.account.id, from, to)?))
}
