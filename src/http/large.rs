//! Large answers: how many of them are in memory at once, and for how long.
//!
//! Nearly every answer is small and nothing here touches it. A large one stays
//! in memory until it is read, and whoever does not read it would keep as many
//! as there are connections. So only a few are held at once, one for each
//! user. A request that comes on top forgets its answer, waits for a place and
//! makes it again.

use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll, ready};
use std::time::Duration;

use axum::Extension;
use axum::body::{Body, Bytes, HttpBody};
use axum::extract::{Request, State};
use axum::http::Method;
use axum::middleware::Next;
use axum::response::Response;
use hyper::body::{Frame, SizeHint};
use tokio::sync::Notify;
use tokio::time::timeout;

use super::{App, Me, Shared, now};
use crate::error::AppError;
use crate::server::{OneTime, Pace, Queue};
use crate::store::KeyHolder;

/// Every connection may hold a smaller one.
const LARGE_BYTES: u64 = 64 * 1024;
/// Of all users together.
const AT_ONCE: usize = 2;
/// For a place; less than the patience of the page.
const WAIT: Duration = Duration::from_secs(15);
/// The answer lives until its last part is taken, not only the first one.
const PART_BYTES: usize = 16 * 1024;

/// In an answer that reads its parts only when they are sent: it is never in
/// memory, however long it is.
#[derive(Clone)]
pub struct InParts;

#[derive(Clone, Default)]
pub struct Places(Arc<Inner>);

#[derive(Default)]
struct Inner {
    /// The user of each large answer on its way.
    users: Mutex<Vec<i64>>,
    freed: Notify,
    /// Those who wait; a reader that has stopped is let go sooner for them.
    queue: Queue,
}

/// One large answer may be in memory as long as this lives.
struct Place {
    places: Places,
    user: i64,
}

impl Drop for Place {
    fn drop(&mut self) {
        let mut users = self.places.users();
        if let Some(at) = users.iter().position(|user| *user == self.user) {
            users.swap_remove(at);
        }
        drop(users);
        self.places.0.freed.notify_waiters();
    }
}

impl Places {
    fn users(&self) -> MutexGuard<'_, Vec<i64>> {
        self.0.users.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn free(&self, user: i64) -> Option<Place> {
        let mut users = self.users();
        let free = users.len() < AT_ONCE && !users.contains(&user);
        free.then(|| {
            users.push(user);
            Place {
                places: self.clone(),
                user,
            }
        })
    }

    async fn wait(&self, user: i64) -> Place {
        loop {
            // Made before the look, so that no notice is missed.
            let freed = self.0.freed.notified();
            if let Some(place) = self.free(user) {
                return place;
            }
            freed.await;
        }
    }
}

fn is_large(answer: &Response) -> bool {
    let most = answer.body().size_hint().upper();
    answer.extensions().get::<InParts>().is_none() && most.is_none_or(|most| most > LARGE_BYTES)
}

/// Every question about somebody's data goes through here.
pub async fn few_at_once(
    State(app): Shared,
    Extension(me): Me,
    request: Request,
    next: Next,
) -> Result<Response, AppError> {
    few_of(&app, me.account.id, request, next, || Ok(())).await
}

/// The same for a program with a key: its owner has one place for both.
pub async fn few_of_keys(
    State(app): Shared,
    Extension(holder): Extension<KeyHolder>,
    request: Request,
    next: Next,
) -> Result<Response, AppError> {
    // The key may end while the request waits.
    let still = || app.auth.check_holder(&holder, now());
    few_of(&app, holder.user, request, next, still).await
}

/// `still` fails when the answer may not be given any more after a wait.
async fn few_of(
    app: &App,
    user: i64,
    request: Request,
    next: Next,
    still: impl Fn() -> Result<(), AppError>,
) -> Result<Response, AppError> {
    // A change is done by the time its answer is here, so nobody may be told
    // that it was refused. Its answer is about one entry or a few.
    if !matches!(*request.method(), Method::GET | Method::HEAD) {
        return Ok(next.run(request).await);
    }
    let pace = request.extensions().get::<Pace>().cloned();
    let (parts, body) = request.into_parts();
    let again = parts.clone();
    let answer = next.clone().run(Request::from_parts(parts, body)).await;
    if !is_large(&answer) {
        return Ok(answer);
    }
    if let Some(place) = app.large.free(user) {
        return Ok(held(answer, place, pace));
    }
    drop(answer);
    let place = timeout(WAIT, app.large.wait(user));
    let place = match &pace {
        Some(pace) => pace.wait_for(&app.large.0.queue, place).await,
        // Without the server around it, in tests.
        None => place.await,
    };
    let place = place.map_err(|_| {
        AppError::TooMany("Server teď posílá jiná velká data. Zkus to za chvíli.".to_owned())
    })?;
    still()?;
    let answer = next.run(Request::from_parts(again, Body::empty())).await;
    Ok(if is_large(&answer) {
        held(answer, place, pace)
    } else {
        answer
    })
}

fn held(answer: Response, place: Place, pace: Option<Pace>) -> Response {
    let time = pace.map(|pace| pace.one_time(&place.places.0.queue));
    answer.map(|body| {
        Body::new(Held {
            body,
            ready: Bytes::new(),
            _place: place,
            _time: time,
        })
    })
}

/// An answer that takes a place until its last part is taken.
struct Held {
    body: Body,
    /// What came of it and was not taken yet.
    ready: Bytes,
    _place: Place,
    _time: Option<OneTime>,
}

impl HttpBody for Held {
    type Data = Bytes;
    type Error = axum::Error;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, axum::Error>>> {
        while self.ready.is_empty() {
            match ready!(Pin::new(&mut self.body).poll_frame(cx)) {
                Some(Ok(frame)) => match frame.into_data() {
                    Ok(data) => self.ready = data,
                    Err(other) => return Poll::Ready(Some(Ok(other))),
                },
                end => return Poll::Ready(end),
            }
        }
        let length = self.ready.len().min(PART_BYTES);
        let part = self.ready.split_to(length);
        Poll::Ready(Some(Ok(Frame::data(part))))
    }

    fn is_end_stream(&self) -> bool {
        self.ready.is_empty() && self.body.is_end_stream()
    }

    fn size_hint(&self) -> SizeHint {
        let rest = self.body.size_hint();
        let ready = self.ready.len() as u64;
        let mut hint = SizeHint::new();
        hint.set_lower(rest.lower() + ready);
        if let Some(most) = rest.upper() {
            hint.set_upper(most + ready);
        }
        hint
    }
}

#[cfg(test)]
mod tests {
    use http_body_util::BodyExt;

    use super::*;

    #[tokio::test]
    async fn a_user_has_one_place_and_all_of_them_two() {
        let places = Places::default();
        let first = places.free(1).expect("a place");
        assert!(places.free(1).is_none());
        let second = places.free(2).expect("a place");
        assert!(places.free(3).is_none());
        let soon = Duration::from_millis(20);
        assert!(timeout(soon, places.wait(3)).await.is_err());
        let (third, ()) = tokio::join!(places.wait(3), async { drop(first) });
        assert!(places.free(1).is_none());
        drop((second, third));
        assert!(places.free(1).is_some());
        assert!(places.users().is_empty());
    }

    #[tokio::test]
    async fn an_answer_is_held_until_its_last_part_is_taken() {
        let places = Places::default();
        let whole: Vec<u8> = (0..PART_BYTES * 2 + 5).map(|n| n as u8).collect();
        let place = places.free(1).expect("a place");
        let mut body = held(Response::new(Body::from(whole.clone())), place, None).into_body();
        assert_eq!(body.size_hint().exact(), Some(whole.len() as u64));
        let mut read = Vec::new();
        while !body.is_end_stream() {
            assert_eq!(places.users().len(), 1);
            let frame = body.frame().await.expect("a part").expect("a part");
            let part = frame.into_data().expect("data");
            assert!(part.len() <= PART_BYTES);
            read.extend_from_slice(&part);
            let left = (whole.len() - read.len()) as u64;
            assert_eq!(body.size_hint().exact(), Some(left));
        }
        assert!(read == whole);
        drop(body);
        assert!(places.users().is_empty());
    }
}
