//! What a shortcut of a phone may do with a key: write a meal, ask, write a
//! weight and read a sentence about today. All of it goes the way of the
//! requests of the page; here is only what is different about a shortcut: the
//! key, the shape of its bodies and one sentence as the answer. A refusal is an
//! answer like any other: what a shortcut does with an error status is up to
//! the phone, and it may not show the sentence.

use std::io::{self, Read};
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll, ready};

use axum::body::{Body as HttpBody, Bytes};
use axum::extract::{Request, State};
use axum::http::request::Parts;
use axum::http::{HeaderMap, StatusCode, header};
use axum::middleware::{Next, from_fn, from_fn_with_state};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Extension, Json, Router};
use base64::alphabet::STANDARD;
use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};
use base64::read::DecoderReader;
use hyper::body::{Body as _, Frame};
use jiff::civil::{Date, DateTime};
use jiff::{Timestamp, Zoned};
use serde::de::{Deserializer, Visitor};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tokio::time::timeout;

use super::personal::{Kilograms, weigh};
use super::{Answer, App, BAD_SHAPE, Body, Moment, Shared, entries, now, queries};
use crate::allowance::Left;
use crate::error::AppError;
use crate::estimate::{Failure, Task};
use crate::meal::Meal;
use crate::notice::{self, SoFar, Today};
use crate::overview::{self, DayView};
use crate::photo::Photo;
use crate::server::Pace;
use crate::store::{AnalysisView, Input, KeyHolder, Known, Question, Restart, Store};
use crate::text::tidy;

/// A photo and its thumbnail at their limits, in base64 with line breaks.
const MAX_BODY_BYTES: usize = 900 * 1024;
/// How much of a refused body is read, and thrown away: a photo that nobody
/// made smaller fits.
const MAX_HEARD_BYTES: usize = 8 * 1024 * 1024;
/// Older things are written in the app, where the day is seen.
const LONGEST_AGO_DAYS: i64 = 7;
const LONGEST_AGO: i64 = LONGEST_AGO_DAYS * 24 * 3600;
/// The same text is one request for so many seconds.
const SAME_TEXT: i64 = 2 * 60;

/// Who sends the request.
type Holder = Extension<KeyHolder>;

pub fn router(app: &Arc<App>) -> Router<Arc<App>> {
    Router::new()
        .route("/meal", post(meal))
        .route("/question", post(question))
        .route("/weight", put(weight))
        .route("/today", get(today))
        .fallback(unknown_address)
        .method_not_allowed_fallback(unknown_address)
        .layer(from_fn_with_state(app.clone(), require_key))
        .layer(from_fn(hear_out))
}

// ── answers ────────────────────────────────────────────────────────────────

/// What every answer has, always with the status 200.
#[derive(Serialize)]
struct Said<T> {
    /// Was it done?
    ok: bool,
    /// Why not, for scripts.
    #[serde(skip_serializing_if = "Option::is_none")]
    code: Option<&'static str>,
    message: String,
    /// The message once more when it is worth a notification that nobody asked
    /// for. Else it is missing, not `null`: a shortcut shows it whenever it is
    /// there, and nobody has to know what a phone does with a `null`.
    #[serde(skip_serializing_if = "Option::is_none")]
    remind: Option<String>,
    #[serde(flatten)]
    more: T,
}

impl<T> Said<T> {
    /// `refusal` is the code when it was not done. Every refusal is worth a
    /// reminder: a key that ended must not look like a day with nothing missing.
    fn new(refusal: Option<&'static str>, message: String, more: T) -> Json<Self> {
        Json(Self {
            ok: refusal.is_none(),
            code: refusal,
            remind: refusal.map(|_| message.clone()),
            message,
            more,
        })
    }
}

type Spoken<T> = Result<Json<Said<T>>, Refusal>;

struct Refusal(AppError);

impl From<AppError> for Refusal {
    fn from(error: AppError) -> Self {
        Self(error)
    }
}

impl IntoResponse for Refusal {
    fn into_response(self) -> Response {
        #[derive(Serialize)]
        struct Nothing {}

        let code = match &self.0 {
            AppError::WrongKey => "wrong_key",
            AppError::Wait(_) => "too_many_tries",
            AppError::TooMany(_) => "too_many",
            AppError::Conflict(_) => "conflict",
            AppError::NotFound => "not_found",
            AppError::Db(_) | AppError::Internal(_) => "failed",
            _ => "refused",
        };
        let (_, message) = self.0.answer();
        Said::new(Some(code), message, Nothing {}).into_response()
    }
}

async fn unknown_address() -> (StatusCode, Json<Value>) {
    let message = json!({ "message": notice::NO_ADDRESS, "remind": notice::NO_ADDRESS });
    (StatusCode::NOT_FOUND, Json(message))
}

// ── the key ────────────────────────────────────────────────────────────────

/// The login cookie means nothing here.
async fn require_key(
    State(app): Shared,
    mut request: Request,
    next: Next,
) -> Result<Response, Refusal> {
    let holder = app.auth.key_holder(secret(request.headers()), now())?;
    app.note_use(holder.user);
    request.extensions_mut().insert(holder);
    Ok(next.run(request).await)
}

fn secret(headers: &HeaderMap) -> Option<&str> {
    let value = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    let (scheme, secret) = value.trim().split_once(' ')?;
    scheme
        .eq_ignore_ascii_case("bearer")
        .then_some(secret.trim())
}

// ── listening to the end ───────────────────────────────────────────────────

/// A phone that is still sending when the answer comes and the connection
/// closes reports a broken connection instead of the sentence. So also a
/// refused body is read to its end, without keeping any of it, and a slow
/// phone has the time of an upload for that.
async fn hear_out(request: Request, next: Next) -> Response {
    let (parts, body) = request.into_parts();
    let pace = parts.extensions.get::<Pace>().cloned();
    let mut body = Heard(Arc::new(Mutex::new(Some(body))));
    let heard = HttpBody::new(Heard(body.0.clone()));
    let response = next.run(Request::from_parts(parts, heard)).await;
    if let Some(pace) = pace.filter(|_| !body.is_over()) {
        pace.receiving();
    }
    let mut most = MAX_HEARD_BYTES;
    while let Some(Ok(frame)) = std::future::poll_fn(|cx| Pin::new(&mut body).poll_frame(cx)).await
    {
        let length = frame.data_ref().map_or(0, Bytes::len);
        match most.checked_sub(length) {
            Some(left) => most = left,
            None => break,
        }
    }
    response
}

/// A body that can be read on by somebody else; `None` after its end.
struct Heard(Arc<Mutex<Option<HttpBody>>>);

impl Heard {
    fn lock(&self) -> MutexGuard<'_, Option<HttpBody>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn is_over(&self) -> bool {
        self.lock().is_none()
    }
}

impl hyper::body::Body for Heard {
    type Data = Bytes;
    type Error = axum::Error;

    fn poll_frame(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, axum::Error>>> {
        let mut shared = self.lock();
        let Some(body) = shared.as_mut() else {
            return Poll::Ready(None);
        };
        let frame = ready!(Pin::new(body).poll_frame(cx));
        if !matches!(frame, Some(Ok(_))) {
            *shared = None;
        }
        Poll::Ready(frame)
    }
}

// ── a meal and a question ──────────────────────────────────────────────────

#[derive(Deserialize)]
struct Sent {
    photo: Option<Picture>,
    thumb: Option<Picture>,
    note: Option<String>,
    taken: Option<String>,
}

/// Base64 decoded while it is read, so that the text is not kept too. `None`
/// when it is damaged.
struct Picture(Option<Vec<u8>>);

impl<'de> Deserialize<'de> for Picture {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Decoding;

        impl Visitor<'_> for Decoding {
            type Value = Picture;

            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("a picture in base64")
            }

            fn visit_str<E>(self, text: &str) -> Result<Picture, E> {
                Ok(Picture(decoded(text)))
            }
        }

        deserializer.deserialize_str(Decoding)
    }
}

fn decoded(text: &str) -> Option<Vec<u8>> {
    // Some encoders leave out the padding.
    let config =
        GeneralPurposeConfig::new().with_decode_padding_mode(DecodePaddingMode::Indifferent);
    let engine = GeneralPurpose::new(&STANDARD, config);
    let mut bytes = Vec::with_capacity(text.len() / 4 * 3 + 3);
    DecoderReader::new(Unbroken(text.as_bytes()), &engine)
        .read_to_end(&mut bytes)
        .ok()?;
    Some(bytes)
}

/// A text without its white space.
struct Unbroken<'a>(&'a [u8]);

impl Read for Unbroken<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let mut read = 0;
        while let (Some(place), Some((byte, rest))) = (buffer.get_mut(read), self.0.split_first()) {
            self.0 = rest;
            if !byte.is_ascii_whitespace() {
                *place = *byte;
                read += 1;
            }
        }
        Ok(read)
    }
}

impl Sent {
    fn read(_: &Parts, body: Vec<u8>) -> Result<(Input, Option<String>), AppError> {
        let sent: Self = serde_json::from_slice(&body).map_err(|_| AppError::invalid(BAD_SHAPE))?;
        drop(body);
        // An empty variable of a shortcut is an empty text.
        let bytes = |picture: Option<Picture>| match picture {
            None => Ok(None),
            Some(Picture(None)) => Err(AppError::invalid(notice::BAD_PHOTO)),
            Some(Picture(Some(bytes))) => Ok(Some(bytes).filter(|bytes| !bytes.is_empty())),
        };
        let photo = match (bytes(sent.photo)?, bytes(sent.thumb)?) {
            (None, _) => None,
            (Some(_), None) => return Err(AppError::invalid(notice::NO_THUMB)),
            (Some(large), Some(small)) => Some(Photo::from_parts(&small, &large)?),
        };
        let input = Input {
            note: sent.note.unwrap_or_default(),
            photos: photo.into_iter().collect(),
        };
        Ok((input, sent.taken))
    }
}

/// Receives what a shortcut wants to be looked at, and the time of the photo.
async fn receive(
    app: &App,
    holder: &KeyHolder,
    request: Request,
) -> Result<(Input, Option<String>), AppError> {
    app.check_analyses()?;
    let sent = app
        .uploads
        .receive_as(holder.user, request, MAX_BODY_BYTES, Sent::read)
        .await?;
    // It may have taken minutes.
    app.auth.check_holder(holder)?;
    Ok(sent)
}

/// The key that the page would make for each thing its user does. A shortcut
/// cannot, so it follows from what was sent.
struct RequestKey {
    key: String,
    /// The thing is there already.
    repeated: bool,
}

impl RequestKey {
    fn new(
        store: &Store,
        user: i64,
        kind: &str,
        photo_of: &str,
        input: &Input,
        deleted: &str,
    ) -> Result<Self, AppError> {
        let key = match input.photos.first() {
            Some(photo) => format!("quick-{kind}-{photo_of}{}", photo.fingerprint()),
            None => {
                let now = now();
                let text = Sha256::digest(tidy(&input.note).to_lowercase());
                let beginning = format!("quick-{kind}-text-{}-", hex::encode(&text[..12]));
                let recent = store.recent_key(user, &beginning, now - SAME_TEXT)?;
                recent.unwrap_or_else(|| format!("{beginning}{now}"))
            }
        };
        let made = store.made_by(user, &key).map_err(|error| match error {
            AppError::Conflict(_) => AppError::conflict(deleted),
            error => error,
        })?;
        Ok(Self {
            key,
            repeated: made.is_some(),
        })
    }
}

/// Starts what failed before and was sent again. `old` is how it looks now.
fn started_again<T>(
    old: T,
    failure: Failure,
    restart: impl FnOnce(&T) -> Answer<T>,
) -> Result<T, AppError> {
    match restart(&old) {
        // The limit is still in the way: nothing new to say.
        Err(AppError::Invalid(_))
            if matches!(failure, Failure::DailyLimit | Failure::NotAllowed) =>
        {
            Ok(old)
        }
        started => started.map(|Json(new)| new),
    }
}

#[derive(Serialize)]
struct MealAnswer {
    entry_id: i64,
    done: bool,
}

async fn meal(
    State(app): Shared,
    Extension(holder): Holder,
    request: Request,
) -> Spoken<MealAnswer> {
    let (input, taken) = receive(&app, &holder, request).await?;
    let moment = moment(taken.as_deref(), &app.now())?;
    let (id, meal) = start_meal(&app, holder.user, moment, &input)?;
    let from_photo = !input.photos.is_empty();
    // Nothing large may wait.
    drop(input);
    let look = |store: &Store| said_of_meal(store, holder.user, id, from_photo, app.today());
    let said = result(&app, &holder, look).await?;
    let more = MealAnswer {
        entry_id: id,
        done: said.is_some(),
    };
    // It is written, also when nobody knows its values.
    let message = said.unwrap_or_else(|| notice::counting(meal));
    Ok(Said::new(None, message, more))
}

fn start_meal(
    app: &App,
    user: i64,
    moment: Moment,
    input: &Input,
) -> Result<(i64, Meal), AppError> {
    let mut repeated = false;
    let Json(entry) = entries::analyse_new(app, user, moment, input, |store| {
        let key = RequestKey::new(store, user, "meal", "", input, notice::MEAL_DELETED)?;
        repeated = key.repeated;
        Ok(key.key)
    })?;
    let failure = entry.analysis().and_then(AnalysisView::failure);
    let entry = match failure.filter(|_| repeated && entry.brief().is_none()) {
        None => entry,
        Some(failure) => started_again(entry, failure, |entry| {
            entries::restart(app, user, entry.id(), entry.revision(), &Restart::default())
        })?,
    };
    Ok((entry.id(), entry.meal()))
}

/// `None` while nobody knows it yet.
fn said_of_meal(
    store: &Store,
    user: i64,
    id: i64,
    from_photo: bool,
    today: Date,
) -> Result<Option<String>, AppError> {
    let entry = overview::entry(store, user, id)?;
    if entry.analysis().is_some_and(AnalysisView::is_under_way) {
        return Ok(None);
    }
    if let Some(food) = entry.brief() {
        let day = Some(entry.date()).filter(|date| *date != today);
        let today = known_of(&overview::day(store, user, today)?);
        return Ok(Some(notice::eaten(entry.meal(), day, &food, today)));
    }
    let failure = entry.analysis().and_then(AnalysisView::failure);
    let failure = failure.unwrap_or(Failure::NoFood);
    Ok(Some(notice::not_estimated(
        entry.meal(),
        failure,
        from_photo,
    )))
}

fn known_of(today: &DayView) -> Today {
    Today {
        missing: today.missing(),
        meal_limit: today.meal_limit(),
    }
}

#[derive(Serialize)]
struct QuestionAnswer {
    query_id: i64,
    done: bool,
}

async fn question(
    State(app): Shared,
    Extension(holder): Holder,
    request: Request,
) -> Spoken<QuestionAnswer> {
    let (input, _) = receive(&app, &holder, request).await?;
    let from_photo = !input.photos.is_empty();
    let id = start_question(&app, holder.user, input)?;
    let look = |store: &Store| {
        let now = app.now();
        let query = overview::query(store, holder.user, id, Moment::present(&now)?)?;
        if query.analysis().is_under_way() {
            return Ok(None);
        }
        Ok(Some(match query.first() {
            Some((dish, others)) => {
                let today = overview::day(store, holder.user, now.date())?;
                (None, notice::advice(&dish, others, known_of(&today)))
            }
            None => {
                let failure = query.analysis().failure().unwrap_or(Failure::NoFood);
                let code = match failure {
                    Failure::DailyLimit => "daily_limit",
                    Failure::NotAllowed => "not_allowed",
                    Failure::NoFood => "no_food",
                    _ => "no_estimate",
                };
                (Some(code), notice::no_advice(failure, from_photo))
            }
        }))
    };
    let said = result(&app, &holder, look).await?;
    let more = QuestionAnswer {
        query_id: id,
        done: said.is_some(),
    };
    let (refusal, message) = said.unwrap_or_else(|| (None, notice::THINKING.to_owned()));
    Ok(Said::new(refusal, message, more))
}

fn start_question(app: &App, user: i64, input: Input) -> Result<i64, AppError> {
    let mut repeated = false;
    // Asked on another day, it is another question: the old one may be deleted
    // by then.
    let day = format!("{}-", app.today());
    let question = Question {
        reads: Task::Dishes,
        input,
        asked: now(),
    };
    let Json(query) = queries::ask(app, user, question, |store, input| {
        let deleted = notice::QUESTION_DELETED;
        let key = RequestKey::new(store, user, "question", &day, input, deleted)?;
        repeated = key.repeated;
        Ok(key.key)
    })?;
    let query = match query.analysis().failure().filter(|_| repeated) {
        None => query,
        Some(failure) => started_again(query, failure, |query| {
            queries::restart(app, user, query.id(), query.revision(), &Restart::default())
        })?,
    };
    Ok(query.id())
}

/// Looks until there is something to say, but not long: `None` when the time
/// is over or too many wait already. Between two looks it holds neither the
/// database nor a place of an upload, and it ends with the connection. The last
/// look is after the wait: nothing wakes it when the key or the thing is
/// deleted.
async fn result<T>(
    app: &App,
    holder: &KeyHolder,
    look: impl Fn(&Store) -> Result<Option<T>, AppError>,
) -> Result<Option<T>, AppError> {
    let see = || {
        app.auth.check_holder(holder)?;
        look(&*app.store.lock()?)
    };
    let Some(_place) = app.waiting.enter(holder.user) else {
        return see();
    };
    let mut news = app.news.clone();
    let waiting = async {
        loop {
            news.begin();
            if let Some(said) = see()? {
                return Ok(Some(said));
            }
            news.some().await;
        }
    };
    match timeout(app.shortcut_wait, waiting).await {
        Ok(said) => said,
        Err(_) => see(),
    }
}

// ── times of a shortcut ────────────────────────────────────────────────────

/// ISO 8601; without an offset in the time zone of the server. A day alone is
/// no time.
fn instant(text: &str, now: &Zoned) -> Option<Timestamp> {
    text.parse::<Timestamp>().ok().or_else(|| {
        let local: DateTime = text.contains('T').then(|| text.parse().ok())??;
        Some(local.to_zoned(now.time_zone().clone()).ok()?.timestamp())
    })
}

/// The day and the time when the photo was taken, as the server has them.
fn moment(taken: Option<&str>, now: &Zoned) -> Result<Moment, AppError> {
    let Some(taken) = taken.map(str::trim).filter(|taken| !taken.is_empty()) else {
        return Ok(Moment::default());
    };
    let taken = instant(taken, now).ok_or_else(|| AppError::invalid(notice::BAD_TIME))?;
    let ago = now.timestamp().as_second() - taken.as_second();
    if ago < 0 {
        return Ok(Moment::default());
    }
    if ago > LONGEST_AGO {
        return Err(AppError::invalid(notice::TOO_OLD));
    }
    let taken = taken.to_zoned(now.time_zone().clone());
    Ok(Moment {
        date: Some(taken.date()),
        time: Some(taken.time().into()),
        meal: None,
    })
}

// ── a weight ───────────────────────────────────────────────────────────────

#[derive(Deserialize)]
struct Weighing {
    kg: Amount,
    date: Option<String>,
}

/// As Health gives it: a number, or a text with a unit.
#[derive(Deserialize)]
#[serde(untagged)]
enum Amount {
    Number(f64),
    Text(String),
}

impl Amount {
    fn kilograms(&self) -> Option<f64> {
        let text = match self {
            Self::Number(kg) => return Some(*kg),
            Self::Text(text) => tidy(text).to_lowercase(),
        };
        let number = text.strip_suffix("kg").unwrap_or(&text).trim_end();
        let number = number.replace(',', ".");
        // Rust would read also "inf" and "1e3".
        let plain = number.bytes().all(|c| c.is_ascii_digit() || c == b'.');
        number.parse().ok().filter(|_| plain)
    }
}

#[derive(Serialize)]
struct WeightAnswer {
    saved: bool,
}

fn day_of_weight(date: Option<&str>, now: &Zoned) -> Result<Date, AppError> {
    let Some(date) = date.map(str::trim).filter(|date| !date.is_empty()) else {
        return Ok(now.date());
    };
    let day = instant(date, now)
        .map(|instant| instant.to_zoned(now.time_zone().clone()).date())
        .or_else(|| date.parse().ok().filter(|_| !date.contains('T')))
        .ok_or_else(|| AppError::invalid(notice::BAD_TIME))?;
    // The phone may be where the next day has begun, as with an entry.
    if now.date().tomorrow().is_ok_and(|tomorrow| day > tomorrow) {
        return Err(AppError::invalid(notice::FUTURE_WEIGHT));
    }
    // Before anything is looked up: a key must not find out on which days
    // there is a weight.
    if now.date().duration_since(day).as_hours() > LONGEST_AGO_DAYS * 24 {
        return Err(AppError::invalid(notice::TOO_OLD_WEIGHT));
    }
    Ok(day)
}

async fn weight(
    State(app): Shared,
    Extension(holder): Holder,
    sent: Result<Body<Weighing>, AppError>,
) -> Spoken<WeightAnswer> {
    let Body(sent) = sent?;
    app.auth.check_holder(&holder)?;
    let now = app.now();
    let date = day_of_weight(sent.date.as_deref(), &now)?;
    let day = Some(date).filter(|date| *date != now.date());
    let kg = sent.kg.kilograms();
    let kg = kg.ok_or_else(|| AppError::invalid(notice::BAD_WEIGHT))?;
    // As a page that knows of no weight that day: it can replace none.
    let kilograms = Kilograms {
        kg,
        sure: false,
        known: Known::Nothing,
    };
    let weigh = || weigh(&app, holder.user, date, &kilograms);
    let (refusal, message) = match app.doubts.limited(holder, now.date(), weigh) {
        Ok(true) => (None, notice::weighed(kg, day)),
        // The same for every weight that is sent, also for an unusual one and
        // for the stored one: by a difference a key could find that one out.
        Ok(false) | Err(AppError::WeightChanged(_)) => {
            (Some("already_weighed"), notice::already_weighed(day))
        }
        Err(AppError::Doubt { .. }) => (Some("unusual_weight"), notice::UNUSUAL_WEIGHT.to_owned()),
        Err(error) => return Err(error.into()),
    };
    let saved = refusal.is_none();
    Ok(Said::new(refusal, message, WeightAnswer { saved }))
}

// ── today ──────────────────────────────────────────────────────────────────

#[derive(Serialize)]
struct TodayAnswer {
    fat_left: Option<f64>,
    kcal_left: Option<f64>,
    missing_meal: Option<Meal>,
}

/// From these hours on a main meal should be written.
const EXPECTED: [(i8, Meal); 2] = [(20, Meal::Dinner), (15, Meal::Lunch)];

/// A meal that was probably forgotten. On a day with nothing at all the app is
/// probably not used.
fn missing_meal(hour: i8, is_empty: bool, has: impl Fn(Meal) -> bool) -> Option<Meal> {
    let mut expected = EXPECTED.into_iter().filter(|(from, _)| hour >= *from);
    expected
        .find(|(_, meal)| !is_empty && !has(*meal))
        .map(|(_, meal)| meal)
}

async fn today(State(app): Shared, Extension(holder): Holder) -> Spoken<TodayAnswer> {
    let now = app.now();
    let day = overview::day(&*app.store.lock()?, holder.user, now.date())?;
    let left = day.left();
    let missing_meal = missing_meal(now.hour(), day.is_empty(), |meal| day.has(meal));
    let so_far = SoFar {
        eaten: day.eaten(),
        left,
        missing: day.missing(),
        is_empty: day.is_empty(),
    };
    let message = notice::today(&so_far, missing_meal);
    Ok(so_far_said(left, missing_meal, message))
}

fn so_far_said(left: Left, missing_meal: Option<Meal>, message: String) -> Json<Said<TodayAnswer>> {
    let remind = missing_meal.map(|_| message.clone());
    let more = TodayAnswer {
        fat_left: left.fat,
        kcal_left: left.kcal,
        missing_meal,
    };
    let Json(said) = Said::new(None, message, more);
    Json(Said { remind, ..said })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn now() -> Zoned {
        "2026-12-24T00:30:00+01:00[Europe/Prague]"
            .parse()
            .expect("a time")
    }

    #[test]
    fn a_reminder_is_there_only_with_something_to_say() {
        let left = Left {
            fat: Some(12.0),
            kcal: None,
        };
        let said = |missing| {
            let Json(said) = so_far_said(left, missing, "Věta.".to_owned());
            serde_json::to_value(said).expect("an answer")
        };
        assert_eq!(said(Some(Meal::Dinner))["remind"], "Věta.");
        let nothing = said(None);
        assert_eq!(nothing["message"], "Věta.");
        assert_eq!(nothing.get("remind"), None);
    }

    #[test]
    fn base64_may_have_breaks_and_no_padding() {
        for text in ["AAEC/w==", "AAEC/w", "AA\r\nEC\n/w = =", " AAEC/w==\n"] {
            assert_eq!(decoded(text), Some(vec![0, 1, 2, 255]), "{text}");
        }
        assert_eq!(decoded(""), Some(Vec::new()));
        for text in ["AAEC/w=x", "A", "AA-_", "příliš"] {
            assert_eq!(decoded(text), None, "{text}");
        }
        let long: Vec<u8> = (0..=255).cycle().take(5000).collect();
        let text = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, &long);
        let lines: Vec<_> = text
            .as_bytes()
            .chunks(76)
            .map(String::from_utf8_lossy)
            .collect();
        assert_eq!(decoded(&lines.join("\r\n")), Some(long));
    }

    #[test]
    fn a_photo_belongs_to_the_day_and_time_of_the_server() {
        let read = |text: &str| {
            let moment = moment(Some(text), &now()).map_err(|error| error.to_string())?;
            let time = moment.time.map(|time| time.to_string());
            Ok((moment.date.map(|date| date.to_string()), time))
        };
        let at = |date: &str, time: &str| Ok((Some(date.to_owned()), Some(time.to_owned())));
        assert_eq!(read("2026-12-23T23:50:00+01:00"), at("2026-12-23", "23:50"));
        // Over midnight in both directions.
        assert_eq!(read("2026-12-23T18:15:00-05:00"), at("2026-12-24", "00:15"));
        assert_eq!(read("2026-12-24T07:20:00+09:00"), at("2026-12-23", "23:20"));
        assert_eq!(read("2026-12-23T22:50:00Z"), at("2026-12-23", "23:50"));
        assert_eq!(read("2026-12-23T12:10+0100"), at("2026-12-23", "12:10"));
        assert_eq!(read("2026-12-23T12:10:00"), at("2026-12-23", "12:10"));
        // The clock of the phone is ahead.
        assert_eq!(read("2026-12-25T10:00:00+01:00"), Ok((None, None)));
        assert_eq!(read(" "), Ok((None, None)));
        assert_eq!(read("2026-12-17T00:30:00+01:00"), at("2026-12-17", "00:30"));
        let refused = |message: &str| Err(message.to_owned());
        assert_eq!(read("2026-12-17T00:29:59+01:00"), refused(notice::TOO_OLD));
        for wrong in [
            "včera",
            "2026-12-23",
            "23. 12. 2026 12:10",
            "2026-13-01T10:00",
        ] {
            assert_eq!(read(wrong), refused(notice::BAD_TIME), "{wrong}");
        }
    }

    #[test]
    fn weights_are_read_as_health_writes_them() {
        let read = |text: &str| Amount::Text(text.to_owned()).kilograms();
        for text in ["81,5 kg", "81.5", "81,5kg", "81,5\u{a0}KG", " 81,50 "] {
            assert_eq!(read(text), Some(81.5), "{text}");
        }
        for wrong in [
            "180 lb",
            "81,5 g",
            "",
            "kg",
            "inf",
            "nan",
            "1e2",
            "-81",
            "8.1.5",
            "1 081,5 kg",
        ] {
            assert_eq!(read(wrong), None, "{wrong}");
        }
        let day = |text| day_of_weight(text, &now()).map(|day| day.to_string());
        for (text, expected) in [
            (None, "2026-12-24"),
            (Some(""), "2026-12-24"),
            (Some("2026-12-20"), "2026-12-20"),
            (Some("2026-12-23T22:50:00-01:00"), "2026-12-24"),
            (Some("2026-12-25"), "2026-12-25"),
        ] {
            assert_eq!(day(text).expect("a day"), expected);
        }
        assert!(day(Some("2026-12-26")).is_err() && day(Some("dnes")).is_err());
    }

    #[test]
    fn a_meal_is_missing_only_late_and_on_a_day_with_another() {
        let (lunch, dinner) = (Some(Meal::Lunch), Some(Meal::Dinner));
        for (hour, written, expected) in [
            (14, &[Meal::Breakfast][..], None),
            (15, &[Meal::Breakfast], lunch),
            (19, &[Meal::Lunch], None),
            (20, &[Meal::Lunch], dinner),
            (20, &[Meal::Breakfast], dinner),
            (23, &[Meal::Dinner], lunch),
            (23, &[], None),
        ] {
            let found = missing_meal(hour, written.is_empty(), |meal| written.contains(&meal));
            assert_eq!(found, expected, "{hour} {written:?}");
        }
    }

    #[test]
    fn only_a_bearer_has_a_key() {
        let read = |value: &'static str| {
            let mut headers = HeaderMap::new();
            headers.insert(header::AUTHORIZATION, value.parse().expect("a value"));
            secret(&headers).map(str::to_owned)
        };
        assert_eq!(read("Bearer abc").as_deref(), Some("abc"));
        assert_eq!(read(" bearer  abc ").as_deref(), Some("abc"));
        assert_eq!(read("Basic abc"), None);
        assert_eq!(read("abc"), None);
        assert_eq!(secret(&HeaderMap::new()), None);
    }
}
