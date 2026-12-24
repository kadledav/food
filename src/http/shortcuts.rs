//! The keys for shortcuts, as their owner sees them.

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::{Extension, Json};
use serde::{Deserialize, Serialize};

use super::{Answer, Body, Me, Shared, now};
use crate::error::AppError;
use crate::store::ShortcutKey;

pub async fn list(State(app): Shared, Extension(me): Me) -> Answer<Vec<ShortcutKey>> {
    Ok(Json(app.store.lock()?.shortcut_keys(me.account.id)?))
}

#[derive(Deserialize)]
pub struct NewKey {
    name: String,
}

#[derive(Serialize)]
pub struct Made {
    #[serde(flatten)]
    key: ShortcutKey,
    secret: String,
}

pub async fn add(State(app): Shared, Extension(me): Me, Body(new): Body<NewKey>) -> Answer<Made> {
    let made = app.auth.add_shortcut_key(&me, &new.name, now())?;
    Ok(Json(Made {
        key: made.key,
        secret: made.secret,
    }))
}

pub async fn remove(
    State(app): Shared,
    Extension(me): Me,
    Path(id): Path<i64>,
) -> Result<StatusCode, AppError> {
    app.store.lock()?.remove_shortcut_key(me.account.id, id)?;
    Ok(StatusCode::NO_CONTENT)
}
