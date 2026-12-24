//! "May I eat this?"

use axum::extract::{Path, Query, Request, State};
use axum::http::StatusCode;
use axum::{Extension, Json};
use serde::Deserialize;

use super::entries::Again;
use super::{Answer, App, Body, Me, Moment, Shared, now};
use crate::error::AppError;
use crate::overview::{self, EntryView, QueryView};
use crate::store::Store;

/// Queries on one page of the history.
const PAGE: u32 = 20;

/// Runs a change of a query and shows the query as it is then.
fn changed(
    app: &App,
    user: i64,
    change: impl FnOnce(&Store) -> Result<i64, AppError>,
) -> Answer<QueryView> {
    let today = app.today();
    let view = app.store.lock()?.atomically(|store| {
        let id = change(store)?;
        overview::query(store, user, id, today)
    })?;
    Ok(Json(view))
}

#[derive(Deserialize)]
pub struct Older {
    before: Option<i64>,
}

pub async fn list(
    State(app): Shared,
    Extension(me): Me,
    Query(older): Query<Older>,
) -> Answer<Vec<QueryView>> {
    let today = app.today();
    let store = app.store.lock()?;
    Ok(Json(overview::queries(
        &store,
        me.account.id,
        older.before,
        PAGE,
        today,
    )?))
}

#[derive(Deserialize)]
struct NewQuery {
    key: String,
}

pub async fn add(State(app): Shared, Extension(me): Me, request: Request) -> Answer<QueryView> {
    app.check_analyses()?;
    let user = me.account.id;
    let (new, input) = app.uploads.receive::<NewQuery>(user, request).await?;
    let budget = app.budget();
    let answer = changed(&app, user, |store| {
        store.add_query(user, &new.key, &input, budget, now())
    });
    app.analyst.ring();
    answer
}

pub async fn show(State(app): Shared, Extension(me): Me, Path(id): Path<i64>) -> Answer<QueryView> {
    let today = app.today();
    let store = app.store.lock()?;
    Ok(Json(overview::query(&store, me.account.id, id, today)?))
}

pub async fn remove(
    State(app): Shared,
    Extension(me): Me,
    Path(id): Path<i64>,
) -> Result<StatusCode, AppError> {
    app.store
        .lock()?
        .atomically(|store| store.remove_query(me.account.id, id))?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn analyse_again(
    State(app): Shared,
    Extension(me): Me,
    Path(id): Path<i64>,
    Body(again): Body<Again>,
) -> Answer<QueryView> {
    app.check_analyses()?;
    let user = me.account.id;
    let budget = app.budget();
    let answer = changed(&app, user, |store| {
        store.analyse_query_again(user, id, again.revision, &again.restart, budget, now())?;
        Ok(id)
    });
    app.analyst.ring();
    answer
}

#[derive(Deserialize)]
pub struct Eating {
    revision: i64,
    #[serde(flatten)]
    moment: Moment,
}

pub async fn eat(
    State(app): Shared,
    Extension(me): Me,
    Path((id, position)): Path<(i64, i64)>,
    Body(eating): Body<Eating>,
) -> Answer<EntryView> {
    let user = me.account.id;
    let when = eating.moment.when(&app.now())?;
    let view = app.store.lock()?.atomically(|store| {
        let entry = store.eat_dish(user, id, eating.revision, position, when)?;
        overview::entry(store, user, entry)
    })?;
    Ok(Json(view))
}
