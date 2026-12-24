//! The second step of logging in: turning it on and off, and recovery codes.

use axum::extract::State;
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::{Extension, Json};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{Answer, Body, Me, Shared, now};
use crate::auth::{Proof, RecoveryCodes, SecondStepState};
use crate::error::AppError;

/// An answer that no browser may keep.
fn once(secret: &Value) -> Response {
    ([(header::CACHE_CONTROL, "no-store")], Json(secret)).into_response()
}

fn recovery(new: &RecoveryCodes) -> Response {
    once(&json!({ "recovery": new.codes, "recovery_set": new.set }))
}

pub async fn show(State(app): Shared, Extension(me): Me) -> Answer<Value> {
    Ok(Json(match app.auth.second_step(&me, now())? {
        SecondStepState::Off => json!({ "state": "off" }),
        SecondStepState::Started => json!({ "state": "started" }),
        SecondStepState::On {
            recovery_left,
            recovery_set,
            recovery_seen,
        } => json!({
            "state": "on", "recovery_left": recovery_left, "recovery_set": recovery_set,
            "recovery_seen": recovery_seen,
        }),
    }))
}

pub async fn start(
    State(app): Shared,
    Extension(me): Me,
    Body(proof): Body<Proof>,
) -> Result<Response, AppError> {
    let secret = app.auth.start_second_step(&me, &proof, now()).await?;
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
    Ok(recovery(&codes))
}

pub async fn renew_recovery(
    State(app): Shared,
    Extension(me): Me,
    Body(proof): Body<Proof>,
) -> Result<Response, AppError> {
    let codes = app.auth.renew_recovery_codes(&me, &proof, now()).await?;
    Ok(recovery(&codes))
}

#[derive(Deserialize)]
pub struct Seen {
    recovery_set: u32,
}

pub async fn see_recovery(
    State(app): Shared,
    Extension(me): Me,
    Body(seen): Body<Seen>,
) -> Result<StatusCode, AppError> {
    app.auth.see_recovery_codes(&me, seen.recovery_set)?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn turn_off(
    State(app): Shared,
    Extension(me): Me,
    Body(proof): Body<Proof>,
) -> Result<StatusCode, AppError> {
    app.auth.turn_off_second_step(&me, &proof, now()).await?;
    Ok(StatusCode::NO_CONTENT)
}
