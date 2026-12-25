//! Logging in and out, passwords and the accounts.

use axum::extract::{Path, State};
use axum::http::{HeaderMap, HeaderName, HeaderValue, StatusCode, header};
use axum::response::{AppendHeaders, IntoResponse, Response};
use axum::{Extension, Json};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::google;
use super::{Answer, App, Body, Me, Shared, now, session_of};
use crate::assets;
use crate::auth::{AccountChange, Login, PasswordChange, Proof, SESSION_SECONDS};
use crate::error::AppError;
use crate::models::Expected;
use crate::store::{Account, GoogleLink, Role};

/// The session over plain HTTP (development), and in older versions always.
const PLAIN_SESSION: &str = "food_session";
/// Over HTTPS. Browsers take a cookie of this name only from this very host,
/// so none from a neighbouring subdomain can stand in for it.
const HOST_SESSION: &str = "__Host-food_session";
/// Proves at the next login that the device is known.
const DEVICE: &str = "food_device";
const DEVICE_PATH: &str = "/api/login";

pub fn cookie<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|cookies| cookies.split(';'))
        .find_map(|cookie| cookie.trim().strip_prefix(name)?.strip_prefix('='))
}

/// Without a public host the app runs on plain HTTP (development).
pub fn is_secure(app: &App) -> bool {
    !app.public_hosts.is_empty()
}

fn session_name(app: &App) -> &'static str {
    if is_secure(app) {
        HOST_SESSION
    } else {
        PLAIN_SESSION
    }
}

pub fn session_token<'a>(app: &App, headers: &'a HeaderMap) -> Option<&'a str> {
    cookie(headers, session_name(app))
}

/// The token by which a device is known, if it has logged in before.
pub fn device(headers: &HeaderMap) -> Option<&str> {
    cookie(headers, DEVICE)
}

/// For how many seconds a cookie lives, and whether it comes along when
/// somebody follows a link from another site.
pub enum Lifetime {
    /// It does not.
    Own(i64),
    /// It does: for the way back from Google.
    Attempt(i64),
}

pub fn set_cookie(
    app: &App,
    name: &str,
    token: &str,
    path: &str,
    lifetime: Lifetime,
) -> Result<(HeaderName, HeaderValue), AppError> {
    let secure = if is_secure(app) { "; Secure" } else { "" };
    let (site, max_age) = match lifetime {
        Lifetime::Own(seconds) => ("Strict", seconds),
        Lifetime::Attempt(seconds) => ("Lax", seconds),
    };
    let value = format!(
        "{name}={token}; Path={path}; HttpOnly; SameSite={site}; Max-Age={max_age}{secure}"
    );
    let value = value.parse().map_err(AppError::internal)?;
    Ok((header::SET_COOKIE, value))
}

fn set_session(
    app: &App,
    token: &str,
    max_age: i64,
) -> Result<(HeaderName, HeaderValue), AppError> {
    set_cookie(app, session_name(app), token, "/", Lifetime::Own(max_age))
}

pub fn logged_in(app: &App, login: &Login) -> Result<Response, AppError> {
    let cookies = AppendHeaders([
        set_session(app, &login.session, SESSION_SECONDS)?,
        set_cookie(
            app,
            DEVICE,
            &login.device,
            DEVICE_PATH,
            Lifetime::Own(SESSION_SECONDS),
        )?,
    ]);
    // The one of older versions is of no use any more.
    let old = is_secure(app).then(|| set_cookie(app, PLAIN_SESSION, "", "/", Lifetime::Own(0)));
    let old = old.transpose()?.map(|cookie| AppendHeaders([cookie]));
    Ok((cookies, old, StatusCode::NO_CONTENT).into_response())
}

pub fn known_device(app: &App, device: &str) -> Result<Response, AppError> {
    let cookie = set_cookie(
        app,
        DEVICE,
        device,
        DEVICE_PATH,
        Lifetime::Own(SESSION_SECONDS),
    )?;
    Ok((AppendHeaders([cookie]), StatusCode::NO_CONTENT).into_response())
}

/// Nothing where people log in only by a password.
fn tell_google(app: &App, headers: &HeaderMap, answer: &mut Value) {
    if let Some(offer) = google::offer(app, headers) {
        answer["google"] = offer.into();
    }
}

/// What the logged in account may ask the model for, and what that is like.
#[derive(Serialize)]
struct Analyses {
    available: bool,
    limit: u32,
    spent: u32,
    #[serde(flatten)]
    expected: Expected,
}

/// The first thing a page asks for: what to show.
pub async fn session(State(app): Shared, headers: HeaderMap) -> Result<Response, AppError> {
    let Some(me) = session_of(&app, &headers)? else {
        let state = if app.auth.setup_code()?.is_some() {
            "setup"
        } else {
            "login"
        };
        let mut answer = json!({ "state": state });
        tell_google(&app, &headers, &mut answer);
        if app.auth.is_stuck()? {
            answer["stuck"] = true.into();
        }
        return Ok(Json(answer).into_response());
    };
    let today = app.today();
    let (spent, models) = {
        let store = app.store.lock()?;
        let models = store.models(me.account.id)?;
        (store.analyses_spent(me.account.id, today)?, models)
    };
    let presets = app.presets.as_ref();
    let expected = presets.map(|presets| presets.expected(&models.setting));
    let mut answer = json!({
        "state": "in",
        "user": me.account,
        "today": today,
        "analyses": Analyses {
            available: presets.is_some(),
            limit: app.daily_limit(&me.account),
            spent,
            expected: expected.unwrap_or_default(),
        },
        "product_search": app.search.is_on(),
        "help_video": assets::help_video(),
    });
    tell_google(&app, &headers, &mut answer);
    let answer = Json(answer);
    match session_token(&app, &headers) {
        Some(token) if app.auth.prolong(&me, now())? => {
            let cookie = set_session(&app, token, SESSION_SECONDS)?;
            Ok((AppendHeaders([cookie]), answer).into_response())
        }
        _ => Ok(answer.into_response()),
    }
}

#[derive(Deserialize)]
pub struct Setup {
    code: String,
    name: String,
    password: String,
}

pub async fn set_up(State(app): Shared, Body(form): Body<Setup>) -> Result<Response, AppError> {
    let login = app
        .auth
        .set_up(&form.code, &form.name, &form.password, now())
        .await?;
    logged_in(&app, &login)
}

#[derive(Deserialize)]
pub struct Name {
    name: String,
    password: String,
    /// Of the second step, once the answer asked for it.
    code: Option<String>,
}

pub async fn log_in(
    State(app): Shared,
    headers: HeaderMap,
    Body(form): Body<Name>,
) -> Result<Response, AppError> {
    let device = device(&headers);
    let login = app
        .auth
        .log_in(
            &form.name,
            &form.password,
            form.code.as_deref(),
            device,
            now(),
        )
        .await?;
    logged_in(&app, &login)
}

pub async fn log_out(State(app): Shared, headers: HeaderMap) -> Result<Response, AppError> {
    if let Some(token) = session_token(&app, &headers) {
        app.auth.log_out(token)?;
    }
    let cookie = set_session(&app, "", 0)?;
    // Photos are kept in the cache of the browser.
    let forget = (
        HeaderName::from_static("clear-site-data"),
        HeaderValue::from_static("\"cache\""),
    );
    Ok((AppendHeaders([cookie, forget]), StatusCode::NO_CONTENT).into_response())
}

#[derive(Deserialize)]
pub struct Others {
    /// Also the keys for shortcuts.
    #[serde(default)]
    keys: bool,
}

pub async fn log_out_others(
    State(app): Shared,
    Extension(me): Me,
    Body(Others { keys }): Body<Others>,
) -> Result<Response, AppError> {
    known_device(&app, &app.auth.log_out_others(&me, keys, now())?)
}

pub async fn change_password(
    State(app): Shared,
    Extension(me): Me,
    Body(change): Body<PasswordChange>,
) -> Result<Response, AppError> {
    let device = app.auth.change_password(&me, &change, now()).await?;
    known_device(&app, &device)
}

// ── for administrators ─────────────────────────────────────────────────────

#[derive(Serialize)]
pub struct Listed {
    #[serde(flatten)]
    account: Account,
    google: Option<GoogleLink>,
    /// Is the second step on? Only of administrators, whose accounts it guards
    /// for all the others.
    #[serde(skip_serializing_if = "Option::is_none")]
    second_step: Option<bool>,
}

pub async fn list(State(app): Shared) -> Answer<Vec<Listed>> {
    let store = app.store.lock()?;
    let (all, on) = (
        store.accounts_with_google()?,
        store.users_with_second_step()?,
    );
    let listed = all.into_iter().map(|(account, google)| Listed {
        second_step: (account.role == Role::Admin).then(|| on.contains(&account.id)),
        account,
        google,
    });
    Ok(Json(listed.collect()))
}

#[derive(Deserialize)]
pub struct NewAccount {
    name: String,
    /// Unless only Google lets people in.
    password: Option<String>,
    /// Of the Google account, when only that lets people in.
    email: Option<String>,
    role: Role,
    /// Needed for an administrator, and always with an address.
    proof: Option<Proof>,
}

pub async fn add(
    State(app): Shared,
    Extension(me): Me,
    Body(new): Body<NewAccount>,
) -> Answer<Account> {
    let NewAccount {
        name,
        password,
        email,
        role,
        proof,
    } = new;
    let auth = &app.auth;
    let account = if auth.is_only_google() {
        let email = email.ok_or_else(|| AppError::invalid("Chybí e-mail účtu Googlu."))?;
        let proof = proof.ok_or(AppError::ProofNeeded)?;
        auth.invite_new(&me, &name, role, &email, &proof, now())
            .await?
    } else {
        let password = password.ok_or_else(|| AppError::invalid("Chybí heslo."))?;
        auth.add_account(&me, &name, role, &password, proof.as_ref(), now())
            .await?
    };
    Ok(Json(account))
}

#[derive(Deserialize)]
pub struct Change {
    #[serde(flatten)]
    change: AccountChange,
    /// Needed when it makes an administrator.
    proof: Option<Proof>,
}

pub async fn change(
    State(app): Shared,
    Extension(me): Me,
    Path(id): Path<i64>,
    Body(Change { change, proof }): Body<Change>,
) -> Answer<Account> {
    let changed = app
        .auth
        .change_account(&me, id, change, proof.as_ref(), now());
    Ok(Json(changed.await?))
}

#[derive(Deserialize)]
pub struct Limit {
    revision: i64,
    /// `null` is the default. It must be there: a page that forgot it would
    /// take the limit away.
    #[serde(deserialize_with = "Option::deserialize")]
    limit: Option<u32>,
}

pub async fn limit_analyses(
    State(app): Shared,
    Extension(me): Me,
    Path(id): Path<i64>,
    Body(Limit { revision, limit }): Body<Limit>,
) -> Answer<Account> {
    let account = app.auth.limit_analyses(&me, id, revision, limit, now())?;
    // What waits may have to be refused now.
    app.analyst.ring();
    Ok(Json(account))
}

#[derive(Deserialize)]
pub struct NewPassword {
    password: String,
    proof: Option<Proof>,
}

pub async fn reset_password(
    State(app): Shared,
    Extension(me): Me,
    Path(id): Path<i64>,
    Body(form): Body<NewPassword>,
) -> Result<StatusCode, AppError> {
    app.auth
        .reset_password(&me, id, &form.password, form.proof.as_ref(), now())
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
