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

use super::{Answer, Me, Period, Shared};
use crate::error::AppError;
use crate::export::{Export, Format};
use crate::overview::{self, DayView, Statistics};
use crate::store::Recent;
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
    )?))
}

pub async fn recent(State(app): Shared, Extension(me): Me) -> Answer<Recent> {
    let today = app.today();
    Ok(Json(app.store.lock()?.recent(me.account.id, today)?))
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
