//! Days, statistics and the export.

use std::pin::Pin;
use std::task::{Context, Poll, ready};

use axum::body::{Body, Bytes};
use axum::extract::{Path, Query, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::{Extension, Json};
use hyper::body::{Body as HttpBody, Frame};
use jiff::civil::Date;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::task::yield_now;

use super::{Answer, Me, Moment, Period, Shared};
use crate::error::AppError;
use crate::export::{Export, Format};
use crate::habits::{self, Again, Year};
use crate::meal::Meal;
use crate::nourishment::{self, Advised};
use crate::overview::{self, DayView, Statistics};
use crate::quarter::{self, Quarter};
use crate::report::{self, Report};
use crate::store::RecentItem;
use crate::suggestions::{self, Suggestions};
use crate::summary::{self, Summary};
use crate::week::{self, Week};

pub async fn day(State(app): Shared, Extension(me): Me, Path(date): Path<Date>) -> Answer<DayView> {
    let now = Moment::present(&app.now())?;
    let store = app.store.lock()?;
    Ok(Json(overview::day_at(&store, me.account.id, date, now)?))
}

pub async fn week(State(app): Shared, Extension(me): Me, Path(date): Path<Date>) -> Answer<Week> {
    let store = app.store.lock()?;
    Ok(Json(week::week(&store, me.account.id, date, app.today())?))
}

pub async fn quarter(
    State(app): Shared,
    Extension(me): Me,
    Path(date): Path<Date>,
) -> Answer<Quarter> {
    let store = app.store.lock()?;
    let shown = quarter::quarter(&store, me.account.id, date, app.today())?;
    Ok(Json(shown))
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

pub async fn recent(State(app): Shared, Extension(me): Me) -> Answer<Again> {
    let store = app.store.lock()?;
    Ok(Json(habits::recent(&store, me.account.id, app.today())?))
}

#[derive(Deserialize)]
pub struct Known {
    /// The revision that the phone has.
    known: Option<String>,
}

#[derive(Serialize)]
struct Revised {
    revision: String,
    #[serde(flatten)]
    year: Year,
}

/// Large, so it is sent only to who does not have the same already.
pub async fn eaten(
    State(app): Shared,
    Extension(me): Me,
    Query(Known { known }): Query<Known>,
) -> Result<Response, AppError> {
    let year = habits::year(&*app.store.lock()?, me.account.id, app.today())?;
    let content = serde_json::to_vec(&year).map_err(AppError::internal)?;
    let revision = hex::encode(&Sha256::digest(content)[..16]);
    if known.is_some_and(|known| known == revision) {
        return Ok(StatusCode::NO_CONTENT.into_response());
    }
    Ok(Json(Revised { revision, year }).into_response())
}

#[derive(Deserialize)]
pub struct Named {
    name: String,
}

#[derive(Serialize)]
pub struct Found {
    item: Option<RecentItem>,
}

pub async fn eaten_item(
    State(app): Shared,
    Extension(me): Me,
    Query(Named { name }): Query<Named>,
) -> Answer<Found> {
    let store = app.store.lock()?;
    let item = habits::eaten_item(&store, me.account.id, app.today(), &name)?;
    Ok(Json(Found { item }))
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
        // The server closes the connection then without the end of the answer,
        // so nobody takes the file for a whole one.
        if let Some(Err(error)) = &part {
            tracing::error!(
                cause = error.kind(),
                "an export broke off, the file is not whole"
            );
        }
        Poll::Ready(part.map(|part| part.map(|text| Frame::data(text.into()))))
    }

    fn is_end_stream(&self) -> bool {
        self.export.is_complete()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};

    use http_body_util::BodyExt;
    use jiff::ToSpan;
    use serde_json::json;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::UnixStream;

    use super::*;
    use crate::store::{SharedStore, Store, When};

    const ENTRIES: usize = 400;
    const FIRST: Date = Date::constant(2026, 3, 1);
    const LAST: Date = Date::constant(2026, 3, 10);

    /// The same number of entries every day.
    fn write_diary(store: &Store) -> i64 {
        let user = store.add_first_admin("eva", "-", 0).expect("a user");
        let noon = "12:00".parse().expect("a time");
        let item = json!({ "name": "rýže", "grams": 100, "kcal": 130, "protein": 3,
                           "carbs": 28, "fat": 0.3, "fiber": 0 });
        let content = serde_json::from_value(json!({ "items": [item] })).expect("an entry");
        let written = store.atomically(|store| {
            let days = FIRST.series(1.day()).take_while(|day| *day <= LAST);
            let days = days.flat_map(|day| std::iter::repeat_n(day, ENTRIES / 10));
            days.enumerate().try_for_each(|(n, day)| {
                let key = format!("entry-{n:05}");
                let when = When::new(day, noon, Meal::Lunch, LAST)?;
                store.add_entry(user, &key, when, &content, 0).map(drop)
            })
        });
        written.expect("written");
        user
    }

    /// Keeps what is logged.
    #[derive(Clone, Default)]
    struct Log(Arc<Mutex<Vec<u8>>>);

    impl std::io::Write for Log {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.lock().expect("the log").extend_from_slice(bytes);
            Ok(bytes.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    #[tokio::test]
    async fn an_export_that_breaks_off_is_logged_without_the_diary() {
        let file = format!("food-broken-{}.sqlite", std::process::id());
        let path = std::env::temp_dir().join(file);
        let store = Store::open(&path).expect("a store");
        let user = write_diary(&store);
        let other = rusqlite::Connection::open(&path).expect("the database");
        let spoil = "UPDATE entry SET flags = '[\"tajemství\"]' WHERE id = 300";
        assert_eq!(other.execute(spoil, []), Ok(1));
        drop(other);
        let store = SharedStore::new(store);
        let mut body = Sending::new(Export::new(store, user, FIRST, LAST, Format::Csv));

        let log = Log::default();
        let writer = log.clone();
        let subscriber = tracing_subscriber::fmt()
            .with_writer(move || writer.clone())
            .finish();
        let logged = tracing::subscriber::set_default(subscriber);
        let mut parts = 0;
        let error = loop {
            match body.frame().await.expect("no clean end") {
                Ok(_) => parts += 1,
                Err(error) => break error,
            }
        };
        drop(logged);
        for end in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{end}", path.display()));
        }
        assert!(parts > 1 && !body.is_end_stream());
        assert!(error.to_string().contains("tajemství"), "{error}");
        let log = String::from_utf8(log.0.lock().expect("the log").clone()).expect("a text");
        assert_eq!(log.lines().count(), 1, "{log}");
        assert!(
            log.contains("ERROR") && log.contains("an export broke off"),
            "{log}"
        );
        assert!(!log.contains("tajemství"), "{log}");
    }

    #[tokio::test]
    async fn others_are_served_after_each_part_of_an_export() {
        let file = format!("food-export-{}.sqlite", std::process::id());
        let path = std::env::temp_dir().join(file);
        let store = Store::open(&path).expect("a store");
        let user = write_diary(&store);
        let store = SharedStore::new(store);
        let mut body = Sending::new(Export::new(store, user, FIRST, LAST, Format::Json));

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
