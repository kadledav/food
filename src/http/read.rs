//! What a program may read with a key: the entries of its owner and their
//! photos. Nothing here writes, and nothing else opens to the key.

use std::sync::Arc;

use axum::extract::{Path, Query, Request, State};
use axum::http::{HeaderValue, Method, StatusCode, header};
use axum::middleware::{Next, from_fn_with_state};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Extension, Json, Router};
use serde::Deserialize;

use super::{Answer, App, Period, Shared, bearer, large, now, photos};
use crate::error::AppError;
use crate::reading::Page;
use crate::store::{EntryPlace, KeyHolder, KeyKind};

/// Of one user in a minute: a few years of photos in an hour.
pub const REQUESTS_A_MINUTE: u32 = 300;

/// Who sends the request.
type Holder = Extension<KeyHolder>;

pub fn router(app: &Arc<App>) -> Router<Arc<App>> {
    Router::new()
        .route("/entries", get(entries))
        .route("/photos/{id}/{size}/{version}", get(photo))
        .fallback(async || AppError::NotFound)
        .layer(from_fn_with_state(app.clone(), large::few_of_keys))
        .layer(from_fn_with_state(app.clone(), require_key))
}

/// The login cookie means nothing here. Without a key nobody learns even which
/// addresses there are.
async fn require_key(
    State(app): Shared,
    mut request: Request,
    next: Next,
) -> Result<Response, AppError> {
    let now = now();
    let holder = app
        .auth
        .key_holder(KeyKind::Reading, bearer::secret(request.headers()), now)?;
    if request.method() != Method::GET {
        let allowed = [(header::ALLOW, "GET")];
        return Ok((StatusCode::METHOD_NOT_ALLOWED, allowed).into_response());
    }
    app.reads.count(holder.user, now)?;
    request.extensions_mut().insert(holder);
    Ok(next.run(request).await)
}

#[derive(Deserialize)]
struct After {
    after: Option<EntryPlace>,
}

async fn entries(
    State(app): Shared,
    Extension(holder): Holder,
    Query(period): Query<Period>,
    Query(After { after }): Query<After>,
) -> Answer<Page> {
    let Period { from, to } = period.checked()?;
    let store = app.store.lock()?;
    Ok(Json(Page::read(&store, holder.user, from, to, after)?))
}

async fn photo(
    State(app): Shared,
    Extension(holder): Holder,
    Path(photo): Path<photos::Address>,
) -> Result<Response, AppError> {
    let mut answer = photos::send(&app, holder.user, photo)?;
    // A page may keep it, a program has no place for it but its own.
    answer.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, no-store"),
    );
    Ok(answer)
}
