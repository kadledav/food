//! Entries of the diary.

use axum::extract::{Path, Request, State};
use axum::http::StatusCode;
use axum::{Extension, Json};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{Answer, App, Body, Me, Moment, Shared, Shown, now};
use crate::error::AppError;
use crate::meal::{Clock, Meal};
use crate::overview::{self, EntryView};
use crate::store::{Content, Restart, Store, When};

/// Runs a change of an entry and shows the entry as it is then.
fn changed(
    app: &App,
    user: i64,
    change: impl FnOnce(&Store) -> Result<i64, AppError>,
) -> Answer<EntryView> {
    let view = app.store.lock()?.atomically(|store| {
        let id = change(store)?;
        overview::entry(store, user, id)
    })?;
    Ok(Json(view))
}

#[derive(Deserialize)]
pub struct NewEntry {
    key: String,
    #[serde(flatten)]
    moment: Moment,
    #[serde(flatten)]
    content: Content,
}

pub async fn add(
    State(app): Shared,
    Extension(me): Me,
    Body(new): Body<NewEntry>,
) -> Answer<EntryView> {
    let user = me.account.id;
    let when = new.moment.when(&app.now());
    changed(&app, user, |store| {
        store.add_entry(user, &new.key, when, &new.content, now())
    })
}

#[derive(Deserialize)]
pub struct Making {
    key: String,
    #[serde(flatten)]
    moment: Moment,
}

pub async fn add_to_analyse(
    State(app): Shared,
    Extension(me): Me,
    request: Request,
) -> Answer<EntryView> {
    app.check_analyses()?;
    let user = me.account.id;
    let (new, input) = app.uploads.receive::<Making>(user, request).await?;
    let when = new.moment.when(&app.now());
    let budget = app.budget();
    let answer = changed(&app, user, |store| {
        store.add_entry_to_analyse(user, &new.key, when, &input, budget, now())
    });
    app.analyst.ring();
    answer
}

pub async fn show(State(app): Shared, Extension(me): Me, Path(id): Path<i64>) -> Answer<EntryView> {
    let store = app.store.lock()?;
    Ok(Json(overview::entry(&store, me.account.id, id)?))
}

#[derive(Deserialize)]
pub struct EntryChange {
    revision: i64,
    date: jiff::civil::Date,
    time: Clock,
    meal: Meal,
    #[serde(flatten)]
    content: Content,
}

pub async fn change(
    State(app): Shared,
    Extension(me): Me,
    Path(id): Path<i64>,
    Body(new): Body<EntryChange>,
) -> Answer<EntryView> {
    let user = me.account.id;
    let when = When {
        date: new.date,
        time: new.time,
        meal: new.meal,
    };
    changed(&app, user, |store| {
        store.change_entry(user, id, new.revision, when, &new.content)?;
        Ok(id)
    })
}

pub async fn remove(
    State(app): Shared,
    Extension(me): Me,
    Path(id): Path<i64>,
) -> Result<StatusCode, AppError> {
    app.store
        .lock()?
        .atomically(|store| store.remove_entry(me.account.id, id))?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn copy(
    State(app): Shared,
    Extension(me): Me,
    Path(id): Path<i64>,
    Body(new): Body<Making>,
) -> Answer<EntryView> {
    let user = me.account.id;
    let when = new.moment.when(&app.now());
    changed(&app, user, |store| {
        store.copy_entry(user, id, &new.key, when, now())
    })
}

#[derive(Deserialize)]
pub struct Again {
    pub revision: i64,
    #[serde(flatten)]
    pub restart: Restart,
}

pub async fn analyse_again(
    State(app): Shared,
    Extension(me): Me,
    Path(id): Path<i64>,
    Body(again): Body<Again>,
) -> Answer<EntryView> {
    app.check_analyses()?;
    let user = me.account.id;
    let budget = app.budget();
    let answer = changed(&app, user, |store| {
        store.analyse_entry_again(user, id, again.revision, &again.restart, budget, now())?;
        Ok(id)
    });
    app.analyst.ring();
    answer
}

pub async fn skip_question(
    State(app): Shared,
    Extension(me): Me,
    Path(id): Path<i64>,
    Body(shown): Body<Shown>,
) -> Answer<EntryView> {
    let user = me.account.id;
    changed(&app, user, |store| {
        store.skip_question(user, id, shown.revision)?;
        Ok(id)
    })
}

#[derive(Deserialize)]
pub struct LabelDecision {
    revision: i64,
    /// Put the product among own foods?
    save: bool,
}

pub async fn decide_label(
    State(app): Shared,
    Extension(me): Me,
    Path(id): Path<i64>,
    Body(decision): Body<LabelDecision>,
) -> Answer<Value> {
    let user = me.account.id;
    let (food, entry) = app.store.lock()?.atomically(|store| {
        let food = store.decide_label(user, id, decision.revision, decision.save)?;
        Ok((food, overview::entry(store, user, id)?))
    })?;
    Ok(Json(json!({ "food": food, "entry": entry })))
}
