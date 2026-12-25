//! Which model works for an account, for an administrator.

use axum::extract::{Path, State};
use axum::{Extension, Json};
use serde::{Deserialize, Serialize};

use super::{Answer, Body, Me, Shared, now};
use crate::models::{EFFORTS, Effort, Setting, Worker, offered, usual_price};
use crate::price::MicroDollars;
use crate::store::Account;

/// Costs are of a usual meal, in millionths of a dollar.
#[derive(Serialize)]
pub struct Choice {
    /// Of the account, together with which the setting was read.
    revision: i64,
    setting: Setting,
    /// Something in what was set is not offered any more, so the default holds.
    lost: bool,
    /// What the presets stand on; without a key to the API there is nothing.
    usual: Option<Priced>,
    precise: Option<Priced>,
    models: Vec<Offered>,
    efforts: [Effort; 3],
}

#[derive(Serialize)]
struct Priced {
    #[serde(flatten)]
    worker: Worker,
    /// `null` when nobody knows.
    cost: Option<MicroDollars>,
}

impl From<Worker> for Priced {
    fn from(worker: Worker) -> Self {
        Self {
            cost: usual_price(&worker.model),
            worker,
        }
    }
}

#[derive(Serialize)]
struct Offered {
    model: &'static str,
    cost: MicroDollars,
}

pub async fn choice(State(app): Shared, Path(id): Path<i64>) -> Answer<Choice> {
    let models = app.store.lock()?.models(id)?;
    let presets = app.presets.as_ref();
    Ok(Json(Choice {
        revision: models.revision,
        setting: models.setting,
        lost: models.lost,
        usual: presets.map(|presets| presets.usual().into()),
        precise: presets.map(|presets| presets.precise().into()),
        models: offered()
            .map(|(model, cost)| Offered { model, cost })
            .collect(),
        efforts: EFFORTS,
    }))
}

#[derive(Deserialize)]
pub struct Change {
    revision: i64,
    setting: Setting,
}

pub async fn choose(
    State(app): Shared,
    Extension(me): Me,
    Path(id): Path<i64>,
    Body(Change { revision, setting }): Body<Change>,
) -> Answer<Account> {
    Ok(Json(app.auth.choose_models(
        &me,
        id,
        revision,
        &setting,
        now(),
    )?))
}
