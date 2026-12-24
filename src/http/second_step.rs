//! The second step of logging in: turning it on and off, and recovery codes.

use axum::extract::State;
use axum::http::StatusCode;
use axum::{Extension, Json};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{Answer, Body, Me, Shared, now};
use crate::auth::{Proof, RecoveryCodes, SecondStepState};
use crate::error::AppError;

fn recovery(new: &RecoveryCodes) -> Json<Value> {
    Json(json!({ "recovery": new.codes, "recovery_set": new.set }))
}

pub async fn show(State(app): Shared, Extension(me): Me) -> Answer<Value> {
    Ok(Json(match app.auth.second_step(&me, now())? {
        SecondStepState::Off => json!({ "state": "off" }),
        SecondStepState::Started => json!({ "state": "started" }),
        SecondStepState::On {
            recovery_left,
            recovery_set,
            recovery_seen,
            since,
        } => json!({
            "state": "on", "recovery_left": recovery_left, "recovery_set": recovery_set,
            "recovery_seen": recovery_seen, "since": since,
        }),
    }))
}

pub async fn start(
    State(app): Shared,
    Extension(me): Me,
    Body(proof): Body<Proof>,
) -> Answer<Value> {
    let secret = app.auth.start_second_step(&me, &proof, now()).await?;
    Ok(Json(json!({ "secret": secret })))
}

#[derive(Deserialize)]
pub struct Code {
    code: String,
}

pub async fn confirm(
    State(app): Shared,
    Extension(me): Me,
    Body(form): Body<Code>,
) -> Answer<Value> {
    let codes = app.auth.confirm_second_step(&me, &form.code, now())?;
    Ok(recovery(&codes))
}

pub async fn renew_recovery(
    State(app): Shared,
    Extension(me): Me,
    Body(proof): Body<Proof>,
) -> Answer<Value> {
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
