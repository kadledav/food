//! The waist, and the weight that is kept.

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::{Extension, Json};
use jiff::civil::Date;
use serde::Deserialize;
use serde_json::Value;

use super::personal::{Removal, show_profile};
use super::{Answer, Body, Me, Period, Shared};
use crate::error::AppError;
use crate::keeping::{self, Keeping};
use crate::store::Known;
use crate::waist::{self, Waists};

pub async fn waists(
    State(app): Shared,
    Extension(me): Me,
    Query(period): Query<Period>,
) -> Answer<Waists> {
    let Period { from, to } = period.checked()?;
    let store = app.store.lock()?;
    let waists = waist::waists(&store, me.account.id, from, to, app.today())?;
    Ok(Json(waists))
}

#[derive(Deserialize)]
pub struct Centimetres {
    cm: f64,
    /// Also when it looks like a mistake.
    #[serde(default)]
    sure: bool,
    #[serde(default)]
    known: Known,
}

pub async fn set_waist(
    State(app): Shared,
    Extension(me): Me,
    Path(date): Path<Date>,
    Body(waist): Body<Centimetres>,
) -> Result<StatusCode, AppError> {
    let user = me.account.id;
    app.store.lock()?.atomically(|store| {
        let doubt = waist::doubt(store, user, date, waist.cm)?;
        let written = store.set_waist(user, date, waist.cm, waist.known)?;
        match doubt.filter(|_| written && !waist.sure) {
            // An error takes the waist back.
            Some(message) => Err(AppError::Doubt {
                code: "unusual_waist",
                message,
            }),
            None => Ok(StatusCode::NO_CONTENT),
        }
    })
}

pub async fn remove_waist(
    State(app): Shared,
    Extension(me): Me,
    Path(date): Path<Date>,
    removal: Option<Body<Removal>>,
) -> Result<StatusCode, AppError> {
    let known = removal.map_or(Known::Untold, |Body(removal)| removal.known);
    app.store
        .lock()?
        .atomically(|store| store.remove_waist(me.account.id, date, known))?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn keeping(State(app): Shared, Extension(me): Me) -> Answer<Keeping> {
    let store = app.store.lock()?;
    Ok(Json(keeping::keeping(&store, me.account.id, app.today())?))
}

#[derive(Deserialize)]
pub struct Accepted {
    /// Of the profile.
    revision: i64,
    kg: f64,
}

pub async fn accept_keeping(
    State(app): Shared,
    Extension(me): Me,
    Body(Accepted { revision, kg }): Body<Accepted>,
) -> Answer<Value> {
    let (user, today) = (me.account.id, app.today());
    app.store
        .lock()?
        .atomically(|store| keeping::accept(store, user, revision, kg, today))?;
    show_profile(&app, user)
}

#[derive(Deserialize)]
pub struct Refused {
    reached: f64,
}

pub async fn refuse_keeping(
    State(app): Shared,
    Extension(me): Me,
    Body(Refused { reached }): Body<Refused>,
) -> Result<StatusCode, AppError> {
    keeping::refuse(&*app.store.lock()?, me.account.id, reached)?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct Told {
    date: Date,
}

pub async fn note_told(
    State(app): Shared,
    Extension(me): Me,
    Body(Told { date }): Body<Told>,
) -> Result<StatusCode, AppError> {
    keeping::told(&*app.store.lock()?, me.account.id, date, app.today())?;
    Ok(StatusCode::NO_CONTENT)
}
