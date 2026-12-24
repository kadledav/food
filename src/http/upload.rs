//! Receiving what the model should look at, without holding many photos in
//! memory. The body is JSON, right after it the thumbnail and then the
//! photo, or a few of such pairs; their lengths are in the address.

use std::pin::Pin;

use axum::Extension;
use axum::body::{Body, HttpBody};
use axum::extract::{FromRequestParts, Query, Request};
use axum::http::request::Parts;
use axum::http::{HeaderMap, header};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use tokio::sync::Semaphore;

use super::BAD_SHAPE;
use super::crowd::Crowd;
use crate::error::AppError;
use crate::estimate::Task;
use crate::photo::{MAX_BYTES, Photo};
use crate::server::{Pace, Queue};
use crate::store::Input;

/// Uploads are the largest bodies the app reads; more of them wait.
const AT_ONCE: usize = 2;
/// Received or waiting: one user must not fill the queue for the others.
const AT_ONCE_OF_USER: usize = 3;
/// The text of a recipe has the most.
const MAX_META_BYTES: usize = 16 * 1024;

pub struct Uploads {
    /// One permit for each being received.
    places: Semaphore,
    queue: Queue,
    /// Those on the way.
    users: Crowd,
}

#[derive(Deserialize)]
struct Lengths {
    meta: usize,
    /// 0 when there is no photo. The photo is all that follows.
    #[serde(default)]
    thumb: usize,
    /// For more photos of one meal, instead of `thumb`: the lengths of each
    /// thumbnail and of its photo, separated by commas.
    photos: Option<String>,
}

impl Lengths {
    /// The photos of the body after the JSON, with nothing left over.
    fn photos(&self, mut rest: &[u8]) -> Result<Vec<Photo>, AppError> {
        let Some(listed) = &self.photos else {
            let none = rest.is_empty() && self.thumb == 0;
            let one = (!none).then(|| Photo::from_upload(rest, self.thumb));
            return one.into_iter().collect();
        };
        let lengths: Result<Vec<usize>, _> = listed.split(',').map(str::parse).collect();
        let lengths = lengths.map_err(|_| malformed())?;
        let (pairs, odd) = lengths.as_chunks::<2>();
        if !odd.is_empty() {
            return Err(malformed());
        }
        let mut photos = Vec::with_capacity(pairs.len());
        for [thumb, large] in pairs {
            let (photo, others) = thumb
                .checked_add(*large)
                .and_then(|length| rest.split_at_checked(length))
                .ok_or_else(incomplete)?;
            photos.push(Photo::from_upload(photo, *thumb)?);
            rest = others;
        }
        if rest.is_empty() {
            Ok(photos)
        } else {
            Err(malformed())
        }
    }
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
            users: Crowd::new(AT_ONCE_OF_USER, usize::MAX),
        }
    }

    /// Reads the input for a `task` and what else the JSON says.
    pub async fn receive<T: DeserializeOwned>(
        &self,
        user: i64,
        task: Task,
        request: Request,
    ) -> Result<(T, Input), AppError> {
        let read = |parts: &Parts, body: Vec<u8>| {
            let Query(lengths) =
                Query::<Lengths>::try_from_uri(&parts.uri).map_err(|_| malformed())?;
            let (meta, photos) = body
                .split_at_checked(lengths.meta)
                .filter(|(meta, _)| meta.len() <= MAX_META_BYTES)
                .ok_or_else(malformed)?;
            let meta: Meta<T> = serde_json::from_slice(meta).map_err(|_| malformed())?;
            let input = Input {
                note: meta.note,
                photos: lengths.photos(photos)?,
            };
            Ok((meta.rest, input))
        };
        let most = most_bytes(task);
        self.receive_as(user, request, most, read).await
    }

    /// Reads a body of another shape, of at most so many bytes. It waits for
    /// its turn like all the others and keeps it until `read` is done with it.
    pub async fn receive_as<T>(
        &self,
        user: i64,
        request: Request,
        most: usize,
        read: impl FnOnce(&Parts, Vec<u8>) -> Result<T, AppError>,
    ) -> Result<T, AppError> {
        let length = declared_length(request.headers());
        if length.is_some_and(|length| length > most) {
            return Err(incomplete());
        }
        let _on_the_way = self.users.enter(user).ok_or_else(|| {
            AppError::TooMany(format!(
                "Najednou se můžou nahrávat nejvýš {AT_ONCE_OF_USER} fotky. Počkej, až se dokončí."
            ))
        })?;
        let (mut parts, body) = request.into_parts();
        let place = self.places.acquire();
        let pace = Extension::<Pace>::from_request_parts(&mut parts, &()).await;
        // Without the server around it, in tests, there is none.
        let pace = pace.ok().map(|Extension(pace)| pace);
        let place = match &pace {
            Some(pace) => pace.wait_for(&self.queue, place).await,
            None => place.await,
        };
        let _place = place.map_err(AppError::internal)?;
        let body = read_whole(body, length.unwrap_or(0), most)
            .await
            .ok_or_else(incomplete)?;
        if let Some(pace) = pace {
            pace.received();
        }
        read(&parts, body)
    }
}

/// The body in one buffer: its pieces would each keep the whole buffer that
/// they were received in. `None` when it is too long or incomplete.
async fn read_whole(mut body: Body, expected: usize, most: usize) -> Option<Vec<u8>> {
    let mut bytes = Vec::with_capacity(expected.min(most));
    while let Some(frame) = std::future::poll_fn(|cx| Pin::new(&mut body).poll_frame(cx)).await {
        let Ok(data) = frame.ok()?.into_data() else {
            // Trailers.
            continue;
        };
        if bytes.len() + data.len() > most {
            return None;
        }
        bytes.extend_from_slice(&data);
    }
    Some(bytes)
}

fn most_bytes(task: Task) -> usize {
    MAX_META_BYTES + task.most_photos() * MAX_BYTES
}

fn incomplete() -> AppError {
    AppError::invalid("Fotka je příliš velká nebo nedorazila celá.")
}

fn malformed() -> AppError {
    AppError::invalid(BAD_SHAPE)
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
        let most = most_bytes(Task::Dishes);
        let bytes = read_whole(Body::new(Crumbs(most)), most, most)
            .await
            .expect("a body");
        assert_eq!((bytes.len(), bytes.capacity()), (most, most));
        assert!(bytes.iter().all(|byte| *byte == b'a'));
        // What the client declares only helps.
        let bytes = read_whole(Body::new(Crumbs(most)), 0, most)
            .await
            .expect("a body");
        assert!(bytes.capacity() <= 2 * most);
        assert!(
            read_whole(Body::new(Crumbs(most + 1)), most, most)
                .await
                .is_none()
        );
        let empty = read_whole(Body::empty(), usize::MAX, most)
            .await
            .expect("a body");
        assert_eq!((empty.len(), empty.capacity()), (0, most));
    }
}
