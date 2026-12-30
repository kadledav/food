//! Entries of the diary.

use axum::extract::{Path, Query, Request, State};
use axum::http::StatusCode;
use axum::{Extension, Json};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{Answer, App, Body, Me, Moment, Shared, Shown, now};
use crate::auth::check_session;
use crate::error::AppError;
use crate::estimate::Task;
use crate::meal::{Clock, Meal};
use crate::overview::{self, EntryView};
use crate::store::{Content, Days, Input, LabelDecision, Note, Restart, Store, When};

/// Runs a change of an entry and shows the entry as it is then.
pub(super) fn changed(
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
    let when = new.moment.when(&app.now())?;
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
    let (new, input) = app
        .uploads
        .receive::<Making>(user, Task::Meal, request)
        .await?;
    analyse_new(&app, user, new.moment, &input, |store| {
        check_session(store, &me, now())?;
        Ok(new.key)
    })
}

/// Writes something to be estimated, unless a request with the same key did.
/// `key` gives it, or refuses the request.
pub(super) fn analyse_new(
    app: &App,
    user: i64,
    moment: Moment,
    input: &Input,
    key: impl FnOnce(&Store) -> Result<String, AppError>,
) -> Answer<EntryView> {
    let when = moment.when(&app.now())?;
    let budget = app.budget();
    let answer = changed(app, user, |store| {
        store.add_entry_to_analyse(user, &key(store)?, when, input, budget, now())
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
    meal: Option<Meal>,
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
    let meal = new.meal.unwrap_or_else(|| Meal::usual_at(new.time));
    let today = app.today();
    changed(&app, user, |store| {
        store.check_entry(user, id, new.revision)?;
        let when = When::new(new.date, new.time, meal, today)?;
        store.change_entry(user, id, new.revision, when, &new.content)?;
        Ok(id)
    })
}

#[derive(Deserialize)]
pub struct Deleted {
    revision: Option<i64>,
}

pub async fn remove(
    State(app): Shared,
    Extension(me): Me,
    Path(id): Path<i64>,
    Query(shown): Query<Deleted>,
) -> Result<StatusCode, AppError> {
    app.store
        .lock()?
        .atomically(|store| store.remove_entry(me.account.id, id, shown.revision))?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn note(
    State(app): Shared,
    Extension(me): Me,
    Path(id): Path<i64>,
    Body(new): Body<Note>,
) -> Answer<EntryView> {
    let user = me.account.id;
    let budget = app.check_analyses().map(|()| app.budget());
    let answer = changed(&app, user, |store| {
        store.note_entry(user, id, &new, budget, now())?;
        Ok(id)
    });
    app.analyst.ring();
    answer
}

pub async fn copy(
    State(app): Shared,
    Extension(me): Me,
    Path(id): Path<i64>,
    Body(new): Body<Making>,
) -> Answer<EntryView> {
    let user = me.account.id;
    let when = new.moment.when(&app.now())?;
    changed(&app, user, |store| {
        store.copy_entry(user, id, &new.key, when, now())
    })
}

#[derive(Deserialize)]
pub struct Copying {
    key: String,
    #[serde(flatten)]
    days: Days,
}

pub async fn copy_to_days(
    State(app): Shared,
    Extension(me): Me,
    Path(id): Path<i64>,
    Body(new): Body<Copying>,
) -> Answer<Vec<EntryView>> {
    let user = me.account.id;
    let today = app.today();
    let copies = app.store.lock()?.atomically(|store| {
        let copies = store.copy_entry_to_days(user, id, &new.key, &new.days, today, now())?;
        let copies = copies
            .into_iter()
            .map(|id| overview::entry(store, user, id));
        copies.collect::<Result<_, _>>()
    })?;
    Ok(Json(copies))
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
    restart(&app, me.account.id, id, again.revision, &again.restart)
}

pub(super) fn restart(
    app: &App,
    user: i64,
    id: i64,
    revision: i64,
    restart: &Restart,
) -> Answer<EntryView> {
    app.check_analyses()?;
    let budget = app.budget();
    let answer = changed(app, user, |store| {
        store.analyse_entry_again(user, id, revision, restart, budget, now())?;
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
pub struct Labelled {
    revision: i64,
    #[serde(flatten)]
    decision: LabelDecision,
}

pub async fn decide_label(
    State(app): Shared,
    Extension(me): Me,
    Path(id): Path<i64>,
    Body(Labelled { revision, decision }): Body<Labelled>,
) -> Answer<Value> {
    let user = me.account.id;
    let (food, entry) = app.store.lock()?.atomically(|store| {
        let food = store.decide_label(user, id, revision, &decision)?;
        Ok((food, overview::entry(store, user, id)?))
    })?;
    Ok(Json(json!({ "food": food, "entry": entry })))
}

#[derive(Deserialize)]
pub struct Decision {
    revision: i64,
    position: usize,
    apply: bool,
}

pub async fn decide_proposal(
    State(app): Shared,
    Extension(me): Me,
    Path(id): Path<i64>,
    Body(decision): Body<Decision>,
) -> Answer<EntryView> {
    let user = me.account.id;
    changed(&app, user, |store| {
        let Decision {
            revision,
            position,
            apply,
        } = decision;
        store.decide_proposal(user, id, revision, position, apply)?;
        Ok(id)
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Said {
    revision: i64,
    /// In one whole portion, `None` to take it back.
    grams: Option<f64>,
}

pub async fn say_added_fat(
    State(app): Shared,
    Extension(me): Me,
    Path(id): Path<i64>,
    Body(Said { revision, grams }): Body<Said>,
) -> Answer<EntryView> {
    let user = me.account.id;
    changed(&app, user, |store| {
        store.say_added_fat(user, id, revision, grams)?;
        Ok(id)
    })
}

pub async fn undo_correction(
    State(app): Shared,
    Extension(me): Me,
    Path(id): Path<i64>,
    Body(shown): Body<Shown>,
) -> Answer<EntryView> {
    let user = me.account.id;
    changed(&app, user, |store| {
        store.undo_correction(user, id, shown.revision)?;
        Ok(id)
    })
}

/// Undoes a request whose answer did not arrive.
pub async fn take_back(
    State(app): Shared,
    Extension(me): Me,
    Path(key): Path<String>,
) -> Result<StatusCode, AppError> {
    app.store
        .lock()?
        .atomically(|store| store.take_back(me.account.id, &key, now()))?;
    Ok(StatusCode::NO_CONTENT)
}
