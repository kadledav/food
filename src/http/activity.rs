//! How the app is used and what the model costs: the own numbers for everybody,
//! those of all accounts for an administrator.

use axum::extract::{Path, State};
use axum::{Extension, Json};
use jiff::civil::Date;
use serde::Serialize;

use super::{Answer, Me, Shared};
use crate::activity::{History, Stretch, history, this_week};
use crate::error::AppError;
use crate::models::Preset;
use crate::store::MOST_ANALYSES;

#[derive(Serialize)]
pub struct Own {
    /// Since when the calls of the model are written down.
    since: Date,
    /// Requests started today, and how many there may be.
    spent: u32,
    limit: u32,
    /// Which models work for the account: only the name of it.
    preset: Preset,
    #[serde(flatten)]
    history: History,
}

pub async fn own(State(app): Shared, Extension(me): Me) -> Answer<Own> {
    let today = app.today();
    let user = me.account.id;
    let store = app.store.lock()?;
    Ok(Json(Own {
        since: store.counting_since()?,
        spent: store.analyses_spent(user, today)?,
        limit: app.daily_limit(&me.account),
        preset: store.models(user)?.setting.preset(),
        history: history(&store, user, today)?,
    }))
}

// ── for administrators ─────────────────────────────────────────────────────

#[derive(Serialize)]
pub struct Overview {
    since: Date,
    accounts: Vec<OfAccount>,
    database: Size,
}

#[derive(Serialize)]
struct OfAccount {
    id: i64,
    /// The last day when it was used; `null` is not since `since`.
    used_on: Option<Date>,
    preset: Preset,
    /// A model of its own choice is not offered any more, so the default holds.
    lost_models: bool,
    week: Stretch,
}

/// In bytes.
#[derive(Serialize)]
struct Size {
    bytes: i64,
    photos: i64,
}

pub async fn of_all(State(app): Shared) -> Answer<Overview> {
    let today = app.today();
    let store = app.store.lock()?;
    let accounts = store.accounts()?.into_iter().map(|account| {
        let models = store.models(account.id)?;
        Ok(OfAccount {
            id: account.id,
            used_on: store.used_on(account.id)?,
            preset: models.setting.preset(),
            lost_models: models.lost,
            week: this_week(&store, account.id, today)?,
        })
    });
    Ok(Json(Overview {
        since: store.counting_since()?,
        accounts: accounts.collect::<Result<_, AppError>>()?,
        database: Size {
            bytes: store.size()?,
            photos: store.photo_bytes()?,
        },
    }))
}

#[derive(Serialize)]
pub struct Past {
    since: Date,
    /// Of an account without a limit of its own.
    default_limit: u32,
    most_limit: u32,
    #[serde(flatten)]
    history: History,
}

pub async fn of_one(State(app): Shared, Path(id): Path<i64>) -> Answer<Past> {
    let store = app.store.lock()?;
    // Somebody who is not here has no empty history.
    let account = store.account(id)?;
    Ok(Json(Past {
        since: store.counting_since()?,
        default_limit: app.daily_analyses,
        most_limit: MOST_ANALYSES,
        history: history(&store, account.id, app.today())?,
    }))
}
