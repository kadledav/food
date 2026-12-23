//! Receiving what the model should look at, without holding many photos in
//! memory. The body is JSON, right after it the thumbnail and then the
//! photo; their lengths are in the address.

use axum::Extension;
use axum::body::to_bytes;
use axum::extract::{FromRequestParts, Query, Request};
use axum::http::{HeaderMap, header};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use tokio::sync::Semaphore;

use crate::error::AppError;
use crate::photo::{MAX_BYTES, Photo};
use crate::server::{Pace, Queue};
use crate::store::Input;

/// Uploads are the largest bodies the app reads; more of them wait.
const AT_ONCE: usize = 2;
const MAX_META_BYTES: usize = 8 * 1024;
const MAX_UPLOAD_BYTES: usize = MAX_META_BYTES + MAX_BYTES;

pub struct Uploads {
    /// One permit for each being received.
    places: Semaphore,
    queue: Queue,
}

#[derive(Deserialize)]
struct Lengths {
    meta: usize,
    /// 0 when there is no photo.
    #[serde(default)]
    thumb: usize,
}

#[derive(Deserialize)]
struct Meta<T> {
    #[serde(default)]
    note: String,
    #[serde(flatten)]
    rest: T,
}

impl Uploads {
    pub fn new() -> Self {
        Self {
            places: Semaphore::new(AT_ONCE),
            queue: Queue::default(),
        }
    }

    /// Reads the input and what else the JSON says.
    pub async fn receive<T: DeserializeOwned>(
        &self,
        request: Request,
    ) -> Result<(T, Input), AppError> {
        let incomplete = || AppError::invalid("Fotka je příliš velká nebo nedorazila celá.");
        let malformed = || AppError::invalid("Požadavek nemá správný tvar.");
        if declared_length(request.headers()).is_some_and(|length| length > MAX_UPLOAD_BYTES) {
            return Err(incomplete());
        }
        let (mut parts, body) = request.into_parts();
        let Query(lengths) = Query::<Lengths>::from_request_parts(&mut parts, &())
            .await
            .map_err(|_| malformed())?;
        let place = self.places.acquire();
        let pace = Extension::<Pace>::from_request_parts(&mut parts, &()).await;
        let place = match pace {
            Ok(Extension(pace)) => pace.wait_for(&self.queue, place).await,
            // Without the server around it, in tests.
            Err(_) => place.await,
        };
        let _place = place.map_err(AppError::internal)?;
        let body = to_bytes(body, MAX_UPLOAD_BYTES)
            .await
            .map_err(|_| incomplete())?;
        let (meta, photo) = body
            .split_at_checked(lengths.meta)
            .filter(|(meta, _)| meta.len() <= MAX_META_BYTES)
            .ok_or_else(malformed)?;
        let meta: Meta<T> = serde_json::from_slice(meta).map_err(|_| malformed())?;
        let photo = if photo.is_empty() && lengths.thumb == 0 {
            None
        } else {
            Some(Photo::from_upload(photo, lengths.thumb)?)
        };
        let input = Input {
            note: meta.note,
            photo,
        };
        Ok((meta.rest, input))
    }
}

fn declared_length(headers: &HeaderMap) -> Option<usize> {
    headers
        .get(header::CONTENT_LENGTH)?
        .to_str()
        .ok()?
        .parse()
        .ok()
}
