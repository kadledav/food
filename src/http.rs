//! Routes, request checks and what the handlers share.

mod accounts;
mod activity;
mod barcodes;
mod bearer;
mod crowd;
mod diary;
mod doubts;
mod drafts;
mod entries;
mod figure;
mod google;
mod large;
mod meals;
mod models;
mod personal;
mod personal_keys;
mod photos;
mod products;
mod queries;
mod quick;
mod rate;
mod read;
mod second_step;
mod troubles;
mod upload;

use std::sync::Arc;
use std::time::Duration;

use axum::body::{Body as HttpBody, Bytes};
use axum::extract::rejection::JsonRejection;
use axum::extract::{DefaultBodyLimit, FromRequest, OptionalFromRequest, Request, State};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header};
use axum::middleware::{Next, from_fn, from_fn_with_state};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post, put};
use axum::{Extension, Json, Router};
use jiff::civil::Date;
use jiff::tz::TimeZone;
use jiff::{Timestamp, Zoned};
use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::analyst::{Bell, News};
use crate::assets;
use crate::auth::Auth;
use crate::config::Config;
use crate::error::AppError;
use crate::google::{BACK, Google};
use crate::lookup::Lookup;
use crate::meal::{Clock, Meal};
use crate::models::Presets;
use crate::open_food_facts::OpenFoodFacts;
use crate::product_search::ProductSearch;
use crate::store::{Account, Budget, Role, Session, SharedStore, When};
use crowd::Crowd;
use doubts::Doubts;
use rate::Rate;
use upload::Uploads;

const MAX_BODY_BYTES: usize = 64 * 1024;
/// The only bodies read from somebody who is not logged in.
const MAX_LOGIN_BYTES: usize = 4 * 1024;
/// Requests of shortcuts that may wait for an estimate, of one user and of all:
/// the other connections stay for the pages. More of them are answered at once.
const WAITING_OF_USER: usize = 5;
const WAITING_OF_ALL: usize = 24;

struct App {
    store: SharedStore,
    auth: Auth,
    google: Option<Google>,
    analyst: Bell,
    news: News,
    lookup: Lookup,
    search: ProductSearch,
    uploads: Uploads,
    waiting: Crowd,
    shortcut_wait: Duration,
    doubts: Doubts,
    large: large::Places,
    /// What programs with a key ask.
    reads: Rate,
    time_zone: TimeZone,
    public_hosts: Vec<String>,
    /// The models of the presets. Nothing without a key to the API.
    presets: Option<Presets>,
    daily_analyses: u32,
}

type Shared = State<Arc<App>>;
/// Who asks; every private handler takes it.
type Me = Extension<Session>;
type Answer<T> = Result<Json<T>, AppError>;

impl App {
    fn now(&self) -> Zoned {
        Timestamp::now().to_zoned(self.time_zone.clone())
    }

    fn today(&self) -> Date {
        self.now().date()
    }

    fn budget(&self) -> Budget {
        Budget {
            day: self.today(),
            limit: self.daily_analyses,
        }
    }

    /// How many requests to the model the account may start in a day.
    fn daily_limit(&self, account: &Account) -> u32 {
        account.daily_analyses.unwrap_or(self.daily_analyses)
    }

    /// Whoever only reads should get an answer also when it cannot be noted.
    fn note_use(&self, user: i64) {
        let store = self.store.lock();
        if let Err(error) = store.and_then(|store| store.note_use(user, self.today())) {
            tracing::warn!(error = error.kind(), "the use of an account was not noted");
        }
    }

    fn check_analyses(&self) -> Result<(), AppError> {
        if self.presets.is_some() {
            Ok(())
        } else {
            Err(AppError::invalid(crate::estimate::DISABLED))
        }
    }
}

/// When something was eaten; what is missing follows from the present.
#[derive(Debug, Clone, Copy, Default, Deserialize)]
struct Moment {
    date: Option<Date>,
    time: Option<Clock>,
    meal: Option<Meal>,
}

impl Moment {
    fn present(now: &Zoned) -> Result<When, AppError> {
        Self::default().when(now)
    }

    fn when(self, now: &Zoned) -> Result<When, AppError> {
        let today = now.date();
        let time = self.time.unwrap_or_else(|| now.time().into());
        let meal = self.meal.unwrap_or_else(|| Meal::usual_at(time));
        When::new(self.date.unwrap_or(today), time, meal, today)
    }
}

/// The revision of the thing the page showed.
#[derive(Debug, Deserialize)]
struct Shown {
    revision: i64,
}

/// The first and the last day of a period.
#[derive(Debug, Deserialize)]
struct Period {
    from: Date,
    to: Date,
}

/// Longest period that is answered at once, in days.
const MAX_DAYS: i32 = 366;

impl Period {
    fn checked(self) -> Result<Self, AppError> {
        self.within(MAX_DAYS)
    }

    fn within(self, days: i32) -> Result<Self, AppError> {
        let length = self.from.until(self.to).map_err(AppError::internal)?;
        if (0..days).contains(&length.get_days()) {
            Ok(self)
        } else {
            Err(AppError::invalid(format!(
                "Období musí mít 1 až {days} dní."
            )))
        }
    }
}

/// JSON of a request, with errors in the shape of all others.
struct Body<T>(T);

impl<T: DeserializeOwned, S: Send + Sync> FromRequest<S> for Body<T> {
    type Rejection = AppError;

    async fn from_request(request: Request, state: &S) -> Result<Self, AppError> {
        let Json(body) = <Json<T> as FromRequest<S>>::from_request(request, state)
            .await
            .map_err(bad_body)?;
        Ok(Self(body))
    }
}

/// For requests that may come without a body. One that is there must be an
/// object: an empty list would be one with nothing in it for serde.
impl<T: DeserializeOwned, S: Send + Sync> OptionalFromRequest<S> for Body<T> {
    type Rejection = AppError;

    async fn from_request(request: Request, state: &S) -> Result<Option<Self>, AppError> {
        let (parts, body) = request.into_parts();
        let bytes = Bytes::from_request(Request::from_parts(parts.clone(), body), state)
            .await
            .map_err(|error| bad_body(error.into()))?;
        match bytes.trim_ascii_start().first() {
            None => Ok(None),
            Some(b'{') => {
                let request = Request::from_parts(parts, HttpBody::from(bytes));
                <Self as FromRequest<S>>::from_request(request, state)
                    .await
                    .map(Some)
            }
            Some(_) => Err(AppError::invalid(BAD_SHAPE)),
        }
    }
}

const BAD_SHAPE: &str = "Požadavek nemá správný tvar.";

fn bad_body(error: JsonRejection) -> AppError {
    AppError::invalid(match error {
        JsonRejection::BytesRejection(_) => "Požadavek je příliš velký.",
        _ => BAD_SHAPE,
    })
}

pub fn router(
    config: Config,
    store: SharedStore,
    auth: Auth,
    google: Option<Google>,
    analyst: Bell,
    news: News,
    products: Option<Arc<OpenFoodFacts>>,
) -> Router {
    let app = Arc::new(App {
        lookup: Lookup::new(store.clone(), products.clone()),
        search: ProductSearch::new(products),
        store,
        auth,
        google,
        analyst,
        news,
        uploads: Uploads::new(),
        waiting: Crowd::new(WAITING_OF_USER, WAITING_OF_ALL),
        shortcut_wait: config.shortcut_wait,
        doubts: Doubts::default(),
        large: large::Places::default(),
        reads: Rate::new(read::REQUESTS_A_MINUTE),
        time_zone: config.time_zone,
        public_hosts: config.public_hosts,
        presets: config.analysis.as_ref().map(Presets::from),
        daily_analyses: config.daily_analyses,
    });
    let public = Router::new()
        .route("/session", get(accounts::session))
        .route("/setup", post(accounts::set_up))
        .route("/login", post(accounts::log_in))
        .route("/login/google", post(google::start))
        .route("/login/google/finish", post(google::finish))
        .route("/setup/google", post(google::set_up))
        .layer(DefaultBodyLimit::max(MAX_LOGIN_BYTES));
    let admin = Router::new()
        .route("/users", get(accounts::list).post(accounts::add))
        .route("/users/{id}", put(accounts::change))
        .route("/users/{id}/password", put(accounts::reset_password))
        .route("/users/{id}/google", put(google::write))
        .route("/users/{id}/daily-analyses", put(accounts::limit_analyses))
        .route(
            "/users/{id}/models",
            get(models::choice).put(models::choose),
        )
        .route("/activity", get(activity::of_all))
        .route("/activity/{id}", get(activity::of_one))
        .route_layer(from_fn(require_admin));
    let private = Router::new()
        .route("/logout", post(accounts::log_out))
        .route("/logout/others", post(accounts::log_out_others))
        .route("/password", put(accounts::change_password))
        .route("/usage", get(activity::own))
        .route(
            "/second-step",
            get(second_step::show).post(second_step::start),
        )
        .route("/second-step/confirm", post(second_step::confirm))
        .route("/second-step/recovery", post(second_step::renew_recovery))
        .route(
            "/second-step/recovery/seen",
            post(second_step::see_recovery),
        )
        .route("/second-step/off", post(second_step::turn_off))
        .route("/google", get(google::show))
        .route("/google/link", post(google::link))
        .route("/google/unlink", post(google::unlink))
        .route("/google/prove", post(google::prove))
        .route(
            "/profile",
            get(personal::profile).put(personal::set_profile),
        )
        .route("/weights", get(personal::weights))
        .route("/weights/trend", get(personal::weight_trend))
        .route(
            "/weights/{date}",
            put(personal::set_weight).delete(personal::remove_weight),
        )
        .route("/foods", get(personal::foods).post(personal::add_food))
        .route(
            "/foods/{id}",
            put(personal::change_food).delete(personal::remove_food),
        )
        .route("/barcodes/{code}", get(barcodes::show))
        .route("/products/search", post(products::search))
        .route("/days/{date}", get(diary::day))
        .route("/weeks/{date}", get(diary::week))
        .route("/quarters/{date}", get(diary::quarter))
        .route("/statistics", get(diary::statistics))
        .route("/nourishment", get(diary::nourishment))
        .route("/recent", get(diary::recent))
        .route("/eaten", get(diary::eaten))
        .route("/eaten/item", get(diary::eaten_item))
        .route("/export/{format}", get(diary::export))
        .route("/entries", post(entries::add))
        .route("/entries/analyse", post(entries::add_to_analyse))
        .route(
            "/entries/{id}",
            get(entries::show)
                .put(entries::change)
                .delete(entries::remove),
        )
        .route("/entries/{id}/again", get(meals::before_repeating))
        .route("/entries/{id}/copy", post(entries::copy))
        .route("/entries/{id}/copies", post(entries::copy_to_days))
        .route("/entries/{id}/analyse", post(entries::analyse_again))
        .route("/entries/{id}/note", post(entries::note))
        .route("/entries/{id}/skip-question", post(entries::skip_question))
        .route("/entries/{id}/label", post(entries::decide_label))
        .route("/meals", get(meals::list).post(meals::save))
        .route(
            "/meals/{id}",
            get(meals::before_eating)
                .put(meals::change)
                .delete(meals::remove),
        )
        .route("/meals/{id}/eat", post(meals::eat))
        .route("/drafts", get(drafts::list).post(drafts::add))
        .route("/drafts/{id}", get(drafts::show).delete(drafts::remove))
        .route("/drafts/{id}/analyse", post(drafts::analyse_again))
        .route("/queries", get(queries::list).post(queries::add))
        .route("/queries/{id}", get(queries::show))
        .route("/queries/{id}", delete(queries::remove))
        .route("/queries/{id}/analyse", post(queries::analyse_again))
        .route("/queries/{id}/dishes/{position}/eat", post(queries::eat))
        .route("/entries/{id}/trouble", post(troubles::mark))
        .route(
            "/entries/{id}/undo-correction",
            post(entries::undo_correction),
        )
        .route("/entries/{id}/proposal", post(entries::decide_proposal))
        .route("/entries/{id}/added-fat", post(entries::say_added_fat))
        .route("/troubles", get(troubles::list).post(troubles::add))
        .route("/troubles/patterns", get(troubles::patterns))
        .route(
            "/troubles/{id}",
            put(troubles::change).delete(troubles::remove),
        )
        .route("/corrections", get(personal::corrections))
        .route("/corrections/{id}", delete(personal::remove_correction))
        .route("/suggestions", get(diary::suggestions))
        .route("/summary", get(diary::summary))
        .route("/report", get(diary::report))
        .route("/energy", get(personal::energy))
        .route("/energy/accept", post(personal::accept_energy))
        .route("/energy/refuse", post(personal::refuse_energy))
        .route("/waists", get(figure::waists))
        .route(
            "/waists/{date}",
            put(figure::set_waist).delete(figure::remove_waist),
        )
        .route("/keeping", get(figure::keeping))
        .route("/keeping/accept", post(figure::accept_keeping))
        .route("/keeping/refuse", post(figure::refuse_keeping))
        .route("/keeping/told", post(figure::note_told))
        .route("/keys/{key}", delete(entries::take_back))
        .route(
            "/shortcut-keys",
            get(personal_keys::shortcuts).post(personal_keys::add_shortcut),
        )
        .route(
            "/shortcut-keys/{id}",
            delete(personal_keys::remove_shortcut),
        )
        .route(
            "/reading-keys",
            get(personal_keys::readings).post(personal_keys::add_reading),
        )
        .route("/reading-keys/{id}", delete(personal_keys::remove_reading))
        .route("/photos/{id}/{size}/{version}", get(photos::show))
        .merge(admin)
        .route_layer(from_fn_with_state(app.clone(), large::few_at_once))
        .route_layer(from_fn_with_state(app.clone(), require_login));
    Router::new()
        // Of the three ways in each opens only its own part.
        .nest("/api/quick", quick::router(&app))
        .nest("/api/read", read::router(&app))
        .nest("/api", private.merge(public))
        .route(BACK, get(google::page))
        .fallback(get(assets::serve))
        .layer(from_fn_with_state(app.clone(), check_request))
        // Outside the host check: the container asks for it by address.
        .route("/healthz", get(|| async { "ok" }))
        .layer(DefaultBodyLimit::max(MAX_BODY_BYTES))
        .with_state(app)
}

/// Refuses foreign hosts and cross-site writes; adds the security headers.
async fn check_request(State(app): Shared, request: Request, next: Next) -> Response {
    let headers = request.headers();
    let text = |name| {
        headers
            .get(name)
            .and_then(|value: &HeaderValue| value.to_str().ok())
    };
    let host = text(header::HOST).unwrap_or_default().to_lowercase();
    if !app.public_hosts.is_empty() && !app.public_hosts.contains(&host) {
        return StatusCode::MISDIRECTED_REQUEST.into_response();
    }
    // Another public host is another origin too, and so is the same one
    // without encryption. Only a home without a public host has plain HTTP.
    let is_own = |origin: &str| match origin.split_once("://") {
        Some((scheme, origin)) => {
            origin == host && (scheme == "https" || app.public_hosts.is_empty())
        }
        None => false,
    };
    if !matches!(*request.method(), Method::GET | Method::HEAD)
        && let Some(origin) = text(header::ORIGIN)
        && !is_own(origin)
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    let is_data = request.uri().path().starts_with("/api/");
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    for (name, value) in [
        (
            header::CONTENT_SECURITY_POLICY,
            // `blob:` shows a photo before it is sent. Among the connections it
            // is for WebKit, which was once seen to refuse one of its own while
            // photos were sent; it is only what the page itself has made.
            "default-src 'none'; script-src 'self'; style-src 'self'; \
             img-src 'self' blob:; media-src 'self'; connect-src 'self' blob:; \
             manifest-src 'self'; form-action 'self'; base-uri 'none'; \
             frame-ancestors 'none'",
        ),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (header::REFERRER_POLICY, "no-referrer"),
    ] {
        headers.insert(name, HeaderValue::from_static(value));
    }
    // Whose data it is depends on the login. Photos say what they allow.
    headers
        .entry(header::CACHE_CONTROL)
        .or_insert(HeaderValue::from_static(if is_data {
            "private, no-store"
        } else {
            "no-cache"
        }));
    response
}

/// The user whose page sends the request. Somebody else may have logged in
/// since in the same browser.
const FOOD_USER: &str = "food-user";

async fn require_login(
    State(app): Shared,
    mut request: Request<HttpBody>,
    next: Next,
) -> Result<Response, AppError> {
    let session = session_of(&app, request.headers())?.ok_or(AppError::LoggedOut)?;
    if let Some(expected) = request.headers().get(FOOD_USER)
        && expected.as_bytes() != session.account.id.to_string().as_bytes()
    {
        return Err(AppError::OtherUser);
    }
    app.note_use(session.account.id);
    request.extensions_mut().insert(session);
    Ok(next.run(request).await)
}

async fn require_admin(
    Extension(me): Me,
    request: Request,
    next: Next,
) -> Result<Response, AppError> {
    if me.account.role != Role::Admin {
        return Err(AppError::Forbidden);
    }
    Ok(next.run(request).await)
}

fn session_of(app: &App, headers: &HeaderMap) -> Result<Option<Session>, AppError> {
    match accounts::session_token(app, headers) {
        Some(token) => app.auth.session(token, now()),
        None => Ok(None),
    }
}

fn now() -> i64 {
    Timestamp::now().as_second()
}
