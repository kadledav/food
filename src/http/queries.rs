//! "May I eat this?"

use axum::extract::{Path, Query, Request, State};
use axum::http::StatusCode;
use axum::{Extension, Json};
use serde::Deserialize;

use super::entries::{self, Again};
use super::{Answer, App, Body, Me, Moment, Shared, now};
use crate::error::AppError;
use crate::overview::{self, EntryView, QueryView};
use crate::store::{Input, Restart, Store};

/// Queries on one page of the history.
const PAGE: u32 = 20;

/// Runs a change of a query and shows the query as it is then.
fn changed(
    app: &App,
    user: i64,
    change: impl FnOnce(&Store) -> Result<i64, AppError>,
) -> Answer<QueryView> {
    let present = Moment::present(&app.now())?;
    let view = app.store.lock()?.atomically(|store| {
        let id = change(store)?;
        overview::query(store, user, id, present)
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
    let present = Moment::present(&app.now())?;
    let store = app.store.lock()?;
    Ok(Json(overview::queries(
        &store,
        me.account.id,
        older.before,
        PAGE,
        present,
    )?))
}

#[derive(Deserialize)]
struct NewQuery {
    key: String,
    /// Seconds since 1970, when it waited in the phone.
    asked: Option<i64>,
}

/// How long a question may have waited in the phone. Whole queries are kept
/// for 30 days, and a clock may be wrong.
const LONGEST_WAIT: i64 = 7 * 24 * 3600;

pub async fn add(State(app): Shared, Extension(me): Me, request: Request) -> Answer<QueryView> {
    app.check_analyses()?;
    let user = me.account.id;
    let (new, input) = app.uploads.receive::<NewQuery>(user, request).await?;
    let asked = new.asked.unwrap_or_else(now);
    ask(&app, user, &input, asked, |_| Ok(new.key))
}

/// Asks, unless a request with the same key did.
pub(super) fn ask(
    app: &App,
    user: i64,
    input: &Input,
    asked: i64,
    key: impl FnOnce(&Store) -> Result<String, AppError>,
) -> Answer<QueryView> {
    let budget = app.budget();
    let answer = changed(app, user, |store| {
        let now = now();
        let asked = asked.clamp(now - LONGEST_WAIT, now);
        store.add_query(user, &key(store)?, input, budget, asked, now)
    });
    app.analyst.ring();
    answer
}

pub async fn show(State(app): Shared, Extension(me): Me, Path(id): Path<i64>) -> Answer<QueryView> {
    let present = Moment::present(&app.now())?;
    let store = app.store.lock()?;
    Ok(Json(overview::query(&store, me.account.id, id, present)?))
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
    restart(&app, me.account.id, id, again.revision, &again.restart)
}

pub(super) fn restart(
    app: &App,
    user: i64,
    id: i64,
    revision: i64,
    restart: &Restart,
) -> Answer<QueryView> {
    app.check_analyses()?;
    let budget = app.budget();
    let answer = changed(app, user, |store| {
        store.analyse_query_again(user, id, revision, restart, budget, now())?;
        Ok(id)
    });
    app.analyst.ring();
    answer
}

#[derive(Deserialize)]
pub struct Eating {
    /// Missing in the pages of 0.1.0.
    key: Option<String>,
    revision: i64,
    #[serde(flatten)]
    moment: Moment,
    portion: Option<f64>,
}

pub async fn eat(
    State(app): Shared,
    Extension(me): Me,
    Path((id, position)): Path<(i64, i64)>,
    Body(eating): Body<Eating>,
) -> Answer<EntryView> {
    let user = me.account.id;
    let present = app.now();
    entries::changed(&app, user, |store| {
        let eat = || {
            store.query_at(user, id, eating.revision)?;
            let when = eating.moment.when(&present)?;
            store.eat_dish(user, id, eating.revision, position, when, eating.portion)
        };
        match &eating.key {
            Some(key) => store.make_entry_once(user, key, now(), eat),
            None => eat(),
        }
    })
}
