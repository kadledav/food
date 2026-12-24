//! Logging in by Google. A browser goes there and comes back to a page of the
//! app, which sends what it brought to `finish`: such a request has the cookie
//! of the session too, which the way back from another site does not.

use axum::extract::{Path, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{AppendHeaders, IntoResponse, Response};
use axum::{Extension, Json};
use serde::Deserialize;
use serde_json::{Value, json};

use super::accounts::{self, Lifetime};
use super::{Answer, App, Body, Me, Shared, now, session_of};
use crate::assets;
use crate::auth::Proof;
use crate::error::AppError;
use crate::google::{ATTEMPT_SECONDS, Arrival, Google, Purpose};
use crate::store::Session;

const PLAIN_ATTEMPT: &str = "food_google";
const HOST_ATTEMPT: &str = "__Host-food_google";

fn attempt_name(app: &App) -> &'static str {
    if accounts::is_secure(app) {
        HOST_ATTEMPT
    } else {
        PLAIN_ATTEMPT
    }
}

fn google(app: &App) -> Result<&Google, AppError> {
    app.google.as_ref().ok_or_else(|| {
        AppError::conflict("Přihlášení přes Google tu není zapnuté. Načti aplikaci znovu.")
    })
}

fn back(app: &App, headers: &HeaderMap) -> Option<String> {
    let host = headers.get(header::HOST)?.to_str().ok()?.to_lowercase();
    app.google.as_ref()?.back(&host, &app.public_hosts)
}

/// How this page may log in by Google, `None` for not at all.
pub fn offer(app: &App, headers: &HeaderMap) -> Option<&'static str> {
    if app.auth.is_only_google() {
        Some("only")
    } else {
        back(app, headers).map(|_| "also")
    }
}

/// The address to send the browser to, and the cookie that it comes back with.
fn depart(app: &App, headers: &HeaderMap, purpose: Purpose) -> Result<Response, AppError> {
    let google = google(app)?;
    let back = back(app, headers).ok_or_else(|| {
        AppError::invalid("Na téhle adrese aplikace přihlášení přes Google nefunguje.")
    })?;
    let name = attempt_name(app);
    let begun = accounts::cookie(headers, name);
    let departure = google.depart(purpose, back, begun, now())?;
    let cookie = accounts::set_cookie(
        app,
        name,
        &departure.cookie,
        "/",
        Lifetime::Attempt(ATTEMPT_SECONDS),
    )?;
    let answer = Json(json!({ "address": departure.address }));
    Ok((AppendHeaders([cookie]), answer).into_response())
}

pub async fn start(State(app): Shared, headers: HeaderMap) -> Result<Response, AppError> {
    depart(&app, &headers, Purpose::LogIn)
}

#[derive(Deserialize)]
pub struct Setup {
    code: String,
    name: String,
}

pub async fn set_up(
    State(app): Shared,
    headers: HeaderMap,
    Body(form): Body<Setup>,
) -> Result<Response, AppError> {
    let name = app
        .auth
        .begin_set_up_by_google(&form.code, &form.name, now())?;
    depart(&app, &headers, Purpose::SetUp { name })
}

/// Where Google sends the browser back: the page of the app, which finds what
/// it needs in the address. Nothing is done by coming here.
pub async fn page() -> Response {
    let mut response = assets::page();
    let headers = response.headers_mut();
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

#[derive(Deserialize)]
pub struct Return {
    state: String,
    code: String,
}

pub async fn finish(
    State(app): Shared,
    headers: HeaderMap,
    Body(form): Body<Return>,
) -> Result<Response, AppError> {
    arrive(&app, &headers, &form)
        .await
        .inspect_err(|error| app.auth.note_refused_return(error, now()))
}

async fn arrive(app: &App, headers: &HeaderMap, form: &Return) -> Result<Response, AppError> {
    let device = accounts::device(headers);
    let arrival = Arrival {
        cookie: accounts::cookie(headers, attempt_name(app)),
        state: &form.state,
        code: &form.code,
        is_known: app.auth.is_known_device(device, now())?,
    };
    let (purpose, identity) = google(app)?.arrive(arrival, now()).await?;
    // Whoever has logged out or in meanwhile is not the one who asked for it.
    let same = |user: i64, session: &str| -> Result<Session, AppError> {
        session_of(app, headers)?
            .filter(|me| me.account.id == user && me.digest == session)
            .ok_or(AppError::LostAttempt)
    };
    let mut response = match purpose {
        Purpose::LogIn => accounts::logged_in(app, &app.auth.log_in_by_google(&identity, now())?)?,
        Purpose::SetUp { name } => {
            let login = app.auth.set_up_by_google(&name, &identity, now())?;
            accounts::logged_in(app, &login)?
        }
        Purpose::Link { user, session } => {
            app.auth.link(&same(user, &session)?, &identity, now())?;
            Json(json!({ "done": "link" })).into_response()
        }
        Purpose::Prove { user, session } => {
            app.auth
                .prove_by_google(&same(user, &session)?, &identity, now())?;
            Json(json!({ "done": "proof" })).into_response()
        }
    };
    let over = accounts::set_cookie(app, attempt_name(app), "", "/", Lifetime::Attempt(0))?;
    response.headers_mut().append(over.0, over.1);
    Ok(response)
}

/// What the own account has, and for how long its person counts as proved.
pub async fn show(State(app): Shared, Extension(me): Me) -> Answer<Value> {
    let link = app.auth.google_of(&me)?;
    let proved = app.auth.proof_left(&me, now());
    Ok(Json(json!({ "link": link, "proved": proved })))
}

pub async fn link(
    State(app): Shared,
    Extension(me): Me,
    headers: HeaderMap,
    Body(proof): Body<Proof>,
) -> Result<Response, AppError> {
    google(&app)?;
    app.auth.begin_link(&me, &proof, now()).await?;
    let purpose = Purpose::Link {
        user: me.account.id,
        session: me.digest,
    };
    depart(&app, &headers, purpose)
}

pub async fn unlink(
    State(app): Shared,
    Extension(me): Me,
    Body(proof): Body<Proof>,
) -> Result<Response, AppError> {
    let device = app.auth.unlink(&me, &proof, now()).await?;
    accounts::known_device(&app, &device)
}

pub async fn prove(
    State(app): Shared,
    Extension(me): Me,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    let purpose = Purpose::Prove {
        user: me.account.id,
        session: me.digest,
    };
    depart(&app, &headers, purpose)
}

#[derive(Deserialize)]
pub struct Address {
    /// `null` takes Google away.
    email: Option<String>,
    proof: Option<Proof>,
}

/// For an administrator.
pub async fn write(
    State(app): Shared,
    Extension(me): Me,
    Path(id): Path<i64>,
    Body(form): Body<Address>,
) -> Result<StatusCode, AppError> {
    google(&app)?;
    let proof = form.proof.ok_or(AppError::ProofNeeded)?;
    app.auth
        .set_google(&me, id, form.email.as_deref(), &proof, now())
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
