//! Days, statistics and the export.

use std::pin::Pin;
use std::task::{Context, Poll, ready};

use axum::body::{Body, Bytes};
use axum::extract::{Path, Query, State};
use axum::http::header;
use axum::response::{IntoResponse, Response};
use axum::{Extension, Json};
use hyper::body::{Body as HttpBody, Frame};
use jiff::civil::Date;
use serde::Deserialize;
use tokio::task::yield_now;

use super::{Answer, Me, Moment, Period, Shared};
use crate::error::AppError;
use crate::export::{Export, Format};
use crate::habits::{self, Recent};
use crate::meal::Meal;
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
    Ok((headers, Body::new(Sending::new(export))).into_response())
}

/// An export as the body of an answer. It is made on the only thread, so
/// everybody else gets a turn after each part.
struct Sending {
    export: Export,
    /// The turn of the others, until it is over.
    pause: Option<Pin<Box<dyn Future<Output = ()> + Send>>>,
}

impl Sending {
    fn new(export: Export) -> Self {
        Self {
            export,
            pause: None,
        }
    }
}

impl HttpBody for Sending {
    type Data = Bytes;
    type Error = AppError;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, AppError>>> {
        if let Some(pause) = &mut self.pause {
            ready!(pause.as_mut().poll(cx));
        }
        // Only `yield_now` lets the runtime look at the sockets first. A task
        // that just wakes itself is run again many times before that.
        self.pause = Some(Box::pin(yield_now()));
        let part = self.export.next_part().transpose();
        Poll::Ready(part.map(|part| part.map(|text| Frame::data(text.into()))))
    }

    fn is_end_stream(&self) -> bool {
        self.export.is_complete()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use http_body_util::BodyExt;
    use serde_json::json;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::UnixStream;

    use super::*;
    use crate::store::{SharedStore, Store, When};

    /// Entries of one day.
    const ENTRIES: usize = 400;

    fn write_day(store: &Store, day: Date) -> i64 {
        let user = store.add_first_admin("eva", "-", 0).expect("a user");
        let noon = "12:00".parse().expect("a time");
        let when = When::new(day, noon, Meal::Lunch, day).expect("a moment");
        let item = json!({ "name": "rýže", "grams": 100, "kcal": 130, "protein": 3,
                           "carbs": 28, "fat": 0.3, "fiber": 0 });
        let content = serde_json::from_value(json!({ "items": [item] })).expect("an entry");
        let written = store.atomically(|store| {
            (0..ENTRIES).try_for_each(|n| {
                let key = format!("entry-{n:05}");
                store.add_entry(user, &key, when, &content, 0).map(drop)
            })
        });
        written.expect("written");
        user
    }

    #[tokio::test]
    async fn others_are_served_after_each_part_of_an_export() {
        let file = format!("food-export-{}.sqlite", std::process::id());
        let path = std::env::temp_dir().join(file);
        let store = Store::open(&path).expect("a store");
        let day = Date::constant(2026, 3, 1);
        let user = write_day(&store, day);
        let store = SharedStore::new(store);
        let mut body = Sending::new(Export::new(store, user, day, day, Format::Json));

        // Somebody whose every request comes through the runtime's sockets.
        let (mut client, mut server) = UnixStream::pair().expect("sockets");
        let served = Arc::new(AtomicUsize::new(0));
        let count = served.clone();
        let other = tokio::spawn(async move {
            while client.write_all(b"?").await.is_ok() && server.read_u8().await.is_ok() {
                count.fetch_add(1, Ordering::Relaxed);
            }
        });
        let mut parts = 0;
        while let Some(part) = body.frame().await {
            assert!(part.is_ok());
            parts += 1;
        }
        let served = served.load(Ordering::Relaxed);
        other.abort();
        for end in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{end}", path.display()));
        }
        assert!(parts > ENTRIES / 100, "{parts}");
        assert!(served + 2 >= parts, "{served} requests in {parts} parts");
    }
}
