//! Receiving what the model should look at, without holding many photos in
//! memory. The body is JSON, right after it the thumbnail and then the
//! photo; their lengths are in the address.

use std::collections::HashMap;
use std::pin::Pin;
use std::sync::{Mutex, MutexGuard, PoisonError};

use axum::Extension;
use axum::body::{Body, HttpBody};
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
/// Received or waiting: one user must not fill the queue for the others.
const AT_ONCE_OF_USER: usize = 3;
/// The text of a recipe has the most.
const MAX_META_BYTES: usize = 16 * 1024;
const MAX_UPLOAD_BYTES: usize = MAX_META_BYTES + MAX_BYTES;

pub struct Uploads {
    /// One permit for each being received.
    places: Semaphore,
    queue: Queue,
    /// How many each user has on the way.
    users: Mutex<HashMap<i64, usize>>,
}

/// One upload on the way, as long as this lives.
struct OnTheWay<'a> {
    uploads: &'a Uploads,
    user: i64,
}

impl Drop for OnTheWay<'_> {
    fn drop(&mut self) {
        let mut users = self.uploads.users();
        if let Some(count) = users.get_mut(&self.user) {
            *count -= 1;
            if *count == 0 {
                users.remove(&self.user);
            }
        }
    }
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
            users: Mutex::default(),
        }
    }

    fn users(&self) -> MutexGuard<'_, HashMap<i64, usize>> {
        self.users.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn begin(&self, user: i64) -> Result<OnTheWay<'_>, AppError> {
        let mut users = self.users();
        let count = users.entry(user).or_default();
        if *count >= AT_ONCE_OF_USER {
            return Err(AppError::TooMany(format!(
                "Najednou se můžou nahrávat nejvýš {AT_ONCE_OF_USER} fotky. Počkej, až se dokončí."
            )));
        }
        *count += 1;
        Ok(OnTheWay {
            uploads: self,
            user,
        })
    }

    /// Reads the input and what else the JSON says.
    pub async fn receive<T: DeserializeOwned>(
        &self,
        user: i64,
        request: Request,
    ) -> Result<(T, Input), AppError> {
        let incomplete = || AppError::invalid("Fotka je příliš velká nebo nedorazila celá.");
        let malformed = || AppError::invalid("Požadavek nemá správný tvar.");
        let length = declared_length(request.headers());
        if length.is_some_and(|length| length > MAX_UPLOAD_BYTES) {
            return Err(incomplete());
        }
        let _on_the_way = self.begin(user)?;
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
        let body = read(body, length.unwrap_or(0))
            .await
            .ok_or_else(incomplete)?;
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

/// The body in one buffer: its pieces would each keep the whole buffer that
/// they were received in. `None` when it is too long or incomplete.
async fn read(mut body: Body, expected: usize) -> Option<Vec<u8>> {
    let mut bytes = Vec::with_capacity(expected.min(MAX_UPLOAD_BYTES));
    while let Some(frame) = std::future::poll_fn(|cx| Pin::new(&mut body).poll_frame(cx)).await {
        let Ok(data) = frame.ok()?.into_data() else {
            // Trailers.
            continue;
        };
        if bytes.len() + data.len() > MAX_UPLOAD_BYTES {
            return None;
        }
        bytes.extend_from_slice(&data);
    }
    Some(bytes)
}

fn declared_length(headers: &HeaderMap) -> Option<usize> {
    headers
        .get(header::CONTENT_LENGTH)?
        .to_str()
        .ok()?
        .parse()
        .ok()
}

#[cfg(test)]
mod tests {
    use std::convert::Infallible;
    use std::task::{Context, Poll};

    use axum::body::Bytes;
    use hyper::body::Frame;

    use super::*;

    /// This many bytes, each in a piece of its own.
    struct Crumbs(usize);

    impl HttpBody for Crumbs {
        type Data = Bytes;
        type Error = Infallible;

        fn poll_frame(
            mut self: Pin<&mut Self>,
            _: &mut Context<'_>,
        ) -> Poll<Option<Result<Frame<Bytes>, Infallible>>> {
            Poll::Ready(self.0.checked_sub(1).map(|left| {
                self.0 = left;
                Ok(Frame::data(Bytes::from_static(b"a")))
            }))
        }
    }

    #[tokio::test]
    async fn a_body_in_crumbs_takes_one_bounded_buffer() {
        let most = MAX_UPLOAD_BYTES;
        let bytes = read(Body::new(Crumbs(most)), most).await.expect("a body");
        assert_eq!((bytes.len(), bytes.capacity()), (most, most));
        assert!(bytes.iter().all(|byte| *byte == b'a'));
        // What the client declares only helps.
        let bytes = read(Body::new(Crumbs(most)), 0).await.expect("a body");
        assert!(bytes.capacity() <= 2 * most);
        assert!(read(Body::new(Crumbs(most + 1)), most).await.is_none());
        let empty = read(Body::empty(), usize::MAX).await.expect("a body");
        assert_eq!((empty.len(), empty.capacity()), (0, most));
    }

    #[test]
    fn a_user_has_a_few_uploads_at_once() {
        let uploads = Uploads::new();
        let first: Vec<_> = (0..AT_ONCE_OF_USER).map(|_| uploads.begin(1)).collect();
        assert!(first.iter().all(Result::is_ok));
        assert!(matches!(uploads.begin(1), Err(AppError::TooMany(_))));
        assert!(uploads.begin(2).is_ok());
        drop(first);
        assert!(uploads.begin(1).is_ok());
        assert!(uploads.users().is_empty());
    }
}
