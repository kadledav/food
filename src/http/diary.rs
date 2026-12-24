//! Days, statistics and the export.

use std::pin::Pin;
use std::task::{Context, Poll};

use axum::body::{Body, Bytes};
use axum::extract::{Path, Query, State};
use axum::http::header;
use axum::response::{IntoResponse, Response};
use axum::{Extension, Json};
use hyper::body::{Body as HttpBody, Frame};
use jiff::civil::Date;
use serde::Deserialize;

use super::{Answer, Me, Moment, Period, Shared};
use crate::error::AppError;
use crate::export::{Export, Format};
use crate::habits::{self, Recent};
use crate::meal::Meal;
use crate::nourishment::{self, Advised};
use crate::overview::{self, DayView, Statistics};
use crate::report::{self, Report};
use crate::suggestions::{self, Suggestions};
use crate::summary::{self, Summary};
use crate::week::{self, Week};

pub async fn day(State(app): Shared, Extension(me): Me, Path(date): Path<Date>) -> Answer<DayView> {
    let store = app.store.lock()?;
    Ok(Json(overview::day(&store, me.account.id, date)?))
}

pub async fn week(State(app): Shared, Extension(me): Me, Path(date): Path<Date>) -> Answer<Week> {
    let store = app.store.lock()?;
    Ok(Json(week::week(&store, me.account.id, date, app.today())?))
}

pub async fn statistics(
    State(app): Shared,
    Extension(me): Me,
    Query(period): Query<Period>,
) -> Answer<Statistics> {
    let period = period.checked()?;
    let store = app.store.lock()?;
    Ok(Json(overview::statistics(
        &store,
        me.account.id,
        period.from,
        period.to,
        app.today(),
    )?))
}

pub async fn nourishment(
    State(app): Shared,
    Extension(me): Me,
    Query(period): Query<Period>,
) -> Answer<Advised> {
    let Period { from, to } = period.checked()?;
    let store = app.store.lock()?;
    Ok(Json(nourishment::nourishment(
        &store,
        me.account.id,
        from,
        to,
        app.today(),
    )?))
}

pub async fn recent(State(app): Shared, Extension(me): Me) -> Answer<Recent> {
    let store = app.store.lock()?;
    Ok(Json(habits::recent(&store, me.account.id, app.today())?))
}

#[derive(Deserialize)]
pub struct Kind {
    /// Without it what is usual now.
    meal: Option<Meal>,
}

pub async fn suggestions(
    State(app): Shared,
    Extension(me): Me,
    Query(kind): Query<Kind>,
) -> Answer<Suggestions> {
    let now = Moment::present(&app.now())?;
    let meal = kind.meal.unwrap_or(now.meal());
    let store = app.store.lock()?;
    let user = me.account.id;
    Ok(Json(suggestions::suggestions(&store, user, now, meal)?))
}

#[derive(Deserialize)]
pub struct AsOf {
    date: Option<Date>,
}

pub async fn summary(
    State(app): Shared,
    Extension(me): Me,
    Query(as_of): Query<AsOf>,
) -> Answer<Summary> {
    let today = app.today();
    let date = as_of.date.unwrap_or(today);
    let store = app.store.lock()?;
    Ok(Json(summary::summary(&store, me.account.id, date, today)?))
}

/// Longest period of a report: what fits on a few printed pages.
const REPORT_DAYS: i32 = 92;

pub async fn report(
    State(app): Shared,
    Extension(me): Me,
    Query(period): Query<Period>,
) -> Answer<Report> {
    let Period { from, to } = period.within(REPORT_DAYS)?;
    let store = app.store.lock()?;
    Ok(Json(report::report(
        &store,
        me.account.id,
        from,
        to,
        app.today(),
    )?))
}

pub async fn export(
    State(app): Shared,
    Extension(me): Me,
    Path(format): Path<String>,
    Query(period): Query<Period>,
) -> Result<Response, AppError> {
    let (format, content_type) = match format.as_str() {
        "csv" => (Format::Csv, "text/csv; charset=utf-8"),
        "json" => (Format::Json, "application/json"),
        _ => return Err(AppError::NotFound),
    };
    let Period { from, to } = period;
    let extension = if format == Format::Csv { "csv" } else { "json" };
    let name = format!("attachment; filename=\"jidelnicek-{from}-{to}.{extension}\"");
    let export = Export::new(app.store.clone(), me.account.id, from, to, format);
    let headers = [
        (header::CONTENT_TYPE, content_type.to_owned()),
        (header::CONTENT_DISPOSITION, name),
        (header::CACHE_CONTROL, "no-store".to_owned()),
    ];
    Ok((headers, Body::new(Sending(export))).into_response())
}

/// An export as the body of an answer.
struct Sending(Export);

impl HttpBody for Sending {
    type Data = Bytes;
    type Error = AppError;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        _: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, AppError>>> {
        let part = self.0.next_part().transpose();
        Poll::Ready(part.map(|part| part.map(|text| Frame::data(text.into()))))
    }

    fn is_end_stream(&self) -> bool {
        self.0.is_complete()
    }
}
