//! Personal keys as their owner sees them: those for shortcuts and those for
//! programs that read.

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::{Extension, Json};
use serde::{Deserialize, Serialize};

use super::{Answer, App, Body, Me, Shared, now};
use crate::auth::{NewKey, Proof, WantedKey};
use crate::error::AppError;
use crate::store::{KeyKind, PersonalKey, Session};

type Keys = Answer<Vec<PersonalKey>>;

fn list(app: &App, me: &Session, kind: KeyKind) -> Keys {
    Ok(Json(app.store.lock()?.personal_keys(kind, me.account.id)?))
}

fn remove(app: &App, me: &Session, kind: KeyKind, id: i64) -> Result<StatusCode, AppError> {
    app.store
        .lock()?
        .remove_personal_key(kind, me.account.id, id)?;
    Ok(StatusCode::NO_CONTENT)
}

/// The only answer with the secret.
#[derive(Serialize)]
pub struct Made {
    #[serde(flatten)]
    key: PersonalKey,
    secret: String,
}

impl From<NewKey> for Made {
    fn from(NewKey { key, secret }: NewKey) -> Self {
        Self { key, secret }
    }
}

// ── for shortcuts ──────────────────────────────────────────────────────────

pub async fn shortcuts(State(app): Shared, Extension(me): Me) -> Keys {
    list(&app, &me, KeyKind::Shortcut)
}

#[derive(Deserialize)]
pub struct ForShortcut {
    name: String,
    attempt: Option<String>,
}

pub async fn add_shortcut(
    State(app): Shared,
    Extension(me): Me,
    Body(new): Body<ForShortcut>,
) -> Answer<Made> {
    let wanted = WantedKey {
        name: &new.name,
        attempt: new.attempt.as_deref(),
    };
    let made = app.auth.add_shortcut_key(&me, wanted, now())?;
    Ok(Json(made.into()))
}

pub async fn remove_shortcut(
    State(app): Shared,
    Extension(me): Me,
    Path(id): Path<i64>,
) -> Result<StatusCode, AppError> {
    remove(&app, &me, KeyKind::Shortcut, id)
}

// ── for reading ────────────────────────────────────────────────────────────

pub async fn readings(State(app): Shared, Extension(me): Me) -> Keys {
    list(&app, &me, KeyKind::Reading)
}

#[derive(Deserialize)]
pub struct ForReading {
    name: String,
    attempt: Option<String>,
    /// How long it holds.
    days: Option<u32>,
    proof: Option<Proof>,
}

pub async fn add_reading(
    State(app): Shared,
    Extension(me): Me,
    Body(new): Body<ForReading>,
) -> Answer<Made> {
    let wanted = WantedKey {
        name: &new.name,
        attempt: new.attempt.as_deref(),
    };
    let made = app
        .auth
        .add_reading_key(&me, wanted, new.days, new.proof.as_ref(), now())
        .await?;
    Ok(Json(made.into()))
}

pub async fn remove_reading(
    State(app): Shared,
    Extension(me): Me,
    Path(id): Path<i64>,
) -> Result<StatusCode, AppError> {
    remove(&app, &me, KeyKind::Reading, id)
}
