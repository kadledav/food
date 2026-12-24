//! The second step of logging in: turning it on and off, and recovery codes.

use axum::extract::State;
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::{Extension, Json};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{Answer, Body, Me, Shared, now};
use crate::auth::SecondStepState;
use crate::error::AppError;

/// An answer that no browser may keep.
fn once(secret: &Value) -> Response {
    ([(header::CACHE_CONTROL, "no-store")], Json(secret)).into_response()
}

pub async fn show(State(app): Shared, Extension(me): Me) -> Answer<Value> {
    Ok(Json(match app.auth.second_step(&me)? {
        SecondStepState::Off => json!({ "state": "off" }),
        SecondStepState::Started => json!({ "state": "started" }),
        SecondStepState::On {
            recovery_left,
            recovery_set,
        } => {
            json!({ "state": "on", "recovery_left": recovery_left, "recovery_set": recovery_set })
        }
    }))
}

#[derive(Deserialize)]
pub struct Password {
    password: String,
}

pub async fn start(
    State(app): Shared,
    Extension(me): Me,
    Body(form): Body<Password>,
) -> Result<Response, AppError> {
    let secret = app
        .auth
        .start_second_step(&me, &form.password, now())
        .await?;
    Ok(once(&json!({ "secret": secret })))
}

#[derive(Deserialize)]
pub struct Code {
    code: String,
}

pub async fn confirm(
    State(app): Shared,
    Extension(me): Me,
    Body(form): Body<Code>,
) -> Result<Response, AppError> {
    let codes = app.auth.confirm_second_step(&me, &form.code, now())?;
    Ok(once(&json!({ "recovery": codes })))
}

#[derive(Deserialize)]
pub struct Both {
    password: String,
    code: String,
}

pub async fn renew_recovery(
    State(app): Shared,
    Extension(me): Me,
    Body(form): Body<Both>,
) -> Result<Response, AppError> {
    let codes = app
        .auth
        .renew_recovery_codes(&me, &form.password, &form.code, now())
        .await?;
    Ok(once(&json!({ "recovery": codes })))
}

pub async fn turn_off(
    State(app): Shared,
    Extension(me): Me,
    Body(form): Body<Both>,
) -> Result<StatusCode, AppError> {
    app.auth
        .turn_off_second_step(&me, &form.password, &form.code, now())
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
