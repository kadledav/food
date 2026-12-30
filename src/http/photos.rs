//! Sending photos without holding many of them in memory.

use std::pin::Pin;
use std::task::{Context, Poll};

use axum::Extension;
use axum::body::{Body, Bytes};
use axum::extract::{Path, State};
use axum::http::{HeaderValue, header};
use axum::response::{IntoResponse, Response};
use hyper::body::{Body as HttpBody, Frame, SizeHint};
use serde::Deserialize;

use super::large::InParts;
use super::{App, Me, Shared};
use crate::error::AppError;
use crate::photo::Size;
use crate::store::SharedStore;

/// How much of a photo is read from the database at once.
const PART_BYTES: usize = 16 * 1024;

/// Which photo and how large, as in the address.
#[derive(Deserialize)]
pub struct Address {
    id: i64,
    size: String,
    version: String,
}

pub async fn show(
    State(app): Shared,
    Extension(me): Me,
    Path(photo): Path<Address>,
) -> Result<Response, AppError> {
    send(&app, me.account.id, photo)
}

/// Only a photo of this user.
pub fn send(app: &App, user: i64, photo: Address) -> Result<Response, AppError> {
    let Address { id, size, version } = photo;
    let size = match size.as_str() {
        "small" => Size::Small,
        "large" => Size::Large,
        _ => return Err(AppError::NotFound),
    };
    let stored = app.store.lock()?.photo(user, id, &version, size)?;
    let headers = [
        (header::CONTENT_TYPE, HeaderValue::from_static("image/jpeg")),
        (
            header::CACHE_CONTROL,
            HeaderValue::from_static("private, max-age=2592000, immutable"),
        ),
    ];
    let body = Body::new(Sending {
        store: app.store.clone(),
        user,
        id,
        version,
        size,
        sent: 0,
        bytes: stored.bytes,
    });
    Ok((headers, Extension(InParts), body).into_response())
}

/// A photo on its way, read part by part as the phone takes it. However many
/// phones are slow, each costs only a part.
struct Sending {
    store: SharedStore,
    user: i64,
    id: i64,
    version: String,
    size: Size,
    sent: usize,
    bytes: usize,
}

impl Sending {
    fn next_part(&mut self) -> Result<Bytes, AppError> {
        let part = self.store.lock()?.photo_part(
            self.user,
            self.id,
            &self.version,
            self.size,
            self.sent,
            PART_BYTES,
        )?;
        self.sent += part.len();
        Ok(part.into())
    }
}

impl HttpBody for Sending {
    type Data = Bytes;
    type Error = AppError;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        _: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, AppError>>> {
        let part = (self.sent < self.bytes).then(|| self.next_part().map(Frame::data));
        Poll::Ready(part)
    }

    fn is_end_stream(&self) -> bool {
        self.sent >= self.bytes
    }

    fn size_hint(&self) -> SizeHint {
        SizeHint::with_exact((self.bytes - self.sent) as u64)
    }
}
