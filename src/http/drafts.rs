//! Recipes read from a text or a photo, before the user saves them.

use axum::extract::{Path, Request, State};
use axum::http::StatusCode;
use axum::{Extension, Json};
use serde::Deserialize;

use super::entries::Again;
use super::{Answer, App, Body, Me, Shared, now};
use crate::auth::check_session;
use crate::error::AppError;
use crate::estimate::Task;
use crate::store::{Draft, Store};

/// Runs a change of a draft and shows the draft as it is then.
fn changed(
    app: &App,
    user: i64,
    change: impl FnOnce(&Store) -> Result<i64, AppError>,
) -> Answer<Draft> {
    let draft = app.store.lock()?.atomically(|store| {
        let id = change(store)?;
        store.draft(user, id)
    })?;
    Ok(Json(draft))
}

pub async fn list(State(app): Shared, Extension(me): Me) -> Answer<Vec<Draft>> {
    Ok(Json(app.store.lock()?.drafts(me.account.id)?))
}

#[derive(Deserialize)]
struct NewDraft {
    key: String,
}

pub async fn add(State(app): Shared, Extension(me): Me, request: Request) -> Answer<Draft> {
    app.check_analyses()?;
    let user = me.account.id;
    let (new, input) = app
        .uploads
        .receive::<NewDraft>(user, Task::Recipe, request)
        .await?;
    let budget = app.budget();
    let answer = changed(&app, user, |store| {
        check_session(store, &me, now())?;
        store.add_draft(user, &new.key, &input, budget, now())
    });
    app.analyst.ring();
    answer
}

pub async fn show(State(app): Shared, Extension(me): Me, Path(id): Path<i64>) -> Answer<Draft> {
    Ok(Json(app.store.lock()?.draft(me.account.id, id)?))
}

pub async fn remove(
    State(app): Shared,
    Extension(me): Me,
    Path(id): Path<i64>,
) -> Result<StatusCode, AppError> {
    app.store
        .lock()?
        .atomically(|store| store.remove_draft(me.account.id, id))?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn analyse_again(
    State(app): Shared,
    Extension(me): Me,
    Path(id): Path<i64>,
    Body(again): Body<Again>,
) -> Answer<Draft> {
    app.check_analyses()?;
    let user = me.account.id;
    let budget = app.budget();
    let answer = changed(&app, user, |store| {
        store.analyse_draft_again(user, id, again.revision, &again.restart, budget, now())?;
        Ok(id)
    });
    app.analyst.ring();
    answer
}
