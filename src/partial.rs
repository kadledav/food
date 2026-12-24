//! A file of the app that is asked for piece by piece. Safari plays a video
//! only from a server that sends just the bytes it wants.

use std::ops::Range;
use std::pin::Pin;
use std::task::{Context, Poll};

use axum::body::{Body, Bytes};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header};
use axum::response::{IntoResponse, Response};
use hyper::body::{Body as HttpBody, Frame, SizeHint};
use sha2::{Digest, Sha256};

/// Sent at once. Each part has a time of its own, so whoever loads slowly gets
/// all of it, and only who stops loses the connection.
const PART_BYTES: usize = 16 * 1024;

/// Something from the binary itself: no piece of it is ever copied.
pub struct Partial {
    content: &'static [u8],
    content_type: &'static str,
    /// Pieces of two versions must not end up together.
    tag: String,
}

impl Partial {
    pub fn new(content: &'static [u8], content_type: &'static str) -> Self {
        let hash = Sha256::digest(content);
        Self {
            content,
            content_type,
            tag: format!("\"{}\"", hex::encode(&hash[..8])),
        }
    }

    pub fn bytes(&self) -> usize {
        self.content.len()
    }

    pub fn answer(&self, method: &Method, headers: &HeaderMap) -> Response {
        let all = self.content.len();
        let (status, said, piece) = match self.wanted(method, headers) {
            Wanted::Everything => (StatusCode::OK, None, 0..all),
            Wanted::Piece(piece) => {
                let said = format!("bytes {}-{}/{all}", piece.start, piece.end - 1);
                (StatusCode::PARTIAL_CONTENT, Some(said), piece)
            }
            Wanted::Nothing => {
                let said = format!("bytes */{all}");
                (StatusCode::RANGE_NOT_SATISFIABLE, Some(said), 0..0)
            }
        };
        let body = Body::new(Sending(&self.content[piece]));
        let mut answer = (status, body).into_response();
        for (name, value) in [
            (header::CONTENT_TYPE, Some(self.content_type)),
            (header::ACCEPT_RANGES, Some("bytes")),
            (header::ETAG, Some(self.tag.as_str())),
            (header::CONTENT_RANGE, said.as_deref()),
        ] {
            if let Some(value) = value.and_then(|value| HeaderValue::from_str(value).ok()) {
                answer.headers_mut().insert(name, value);
            }
        }
        answer
    }

    fn wanted(&self, method: &Method, headers: &HeaderMap) -> Wanted {
        let text = |name| headers.get(name).and_then(|value| value.to_str().ok());
        // A piece to go on with is of no use when the file has changed since.
        let is_same = text(header::IF_RANGE).is_none_or(|tag| tag == self.tag);
        match text(header::RANGE) {
            Some(range) if method == Method::GET && is_same => wanted(range, self.content.len()),
            _ => Wanted::Everything,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Wanted {
    Everything,
    /// Never empty.
    Piece(Range<usize>),
    /// Only what is behind the end.
    Nothing,
}

/// Reads the header `Range`. What makes no sense is as if it was not there, and
/// so are more pieces at once: no player asks for them.
fn wanted(range: &str, all: usize) -> Wanted {
    let piece = range
        .split_once('=')
        .filter(|(unit, _)| unit.eq_ignore_ascii_case("bytes"))
        .and_then(|(_, piece)| piece.trim().split_once('-'));
    let Some((first, last)) = piece else {
        return Wanted::Everything;
    };
    let piece = match (number(first), number(last)) {
        // From there to the end.
        (Some(first), None) if last.is_empty() => first..all,
        (Some(first), Some(last)) if first <= last => first..last.saturating_add(1).min(all),
        // So many at the end.
        (None, Some(count)) if first.is_empty() => all.saturating_sub(count)..all,
        _ => return Wanted::Everything,
    };
    if piece.is_empty() {
        Wanted::Nothing
    } else {
        Wanted::Piece(piece)
    }
}

/// However long it is: a number that does not fit is behind every end.
fn number(digits: &str) -> Option<usize> {
    let is_number = !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit());
    is_number.then(|| digits.parse().unwrap_or(usize::MAX))
}

/// What is still to be sent.
struct Sending(&'static [u8]);

impl HttpBody for Sending {
    type Data = Bytes;
    type Error = std::convert::Infallible;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        _: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, Self::Error>>> {
        let (part, rest) = self.0.split_at(self.0.len().min(PART_BYTES));
        self.0 = rest;
        let part = (!part.is_empty()).then(|| Ok(Frame::data(Bytes::from_static(part))));
        Poll::Ready(part)
    }

    fn is_end_stream(&self) -> bool {
        self.0.is_empty()
    }

    fn size_hint(&self) -> SizeHint {
        SizeHint::with_exact(self.0.len() as u64)
    }
}

#[cfg(test)]
mod tests {
    use axum::body::to_bytes;

    use super::*;

    /// Two seconds of a drawn picture, made by ffmpeg.
    static FILM: &[u8] = include_bytes!("../tests/fixtures/tiny.mp4");

    struct Got {
        status: u16,
        headers: HeaderMap,
        body: Bytes,
    }

    async fn ask(method: Method, asked: &[(header::HeaderName, &str)]) -> Got {
        let film = Partial::new(FILM, "video/mp4");
        let headers = asked
            .iter()
            .map(|(name, value)| (name.clone(), value.parse().expect("a value")))
            .collect();
        let answer = film.answer(&method, &headers);
        let (parts, body) = answer.into_parts();
        Got {
            status: parts.status.as_u16(),
            headers: parts.headers,
            body: to_bytes(body, FILM.len()).await.expect("a body"),
        }
    }

    #[test]
    fn a_range_is_read_as_the_standard_says() {
        for (range, piece) in [
            ("bytes=0-1", Wanted::Piece(0..2)),
            ("bytes=0-", Wanted::Piece(0..100)),
            ("Bytes=10-19", Wanted::Piece(10..20)),
            ("bytes=99-", Wanted::Piece(99..100)),
            ("bytes=90-500", Wanted::Piece(90..100)),
            ("bytes=5-99999999999999999999999999", Wanted::Piece(5..100)),
            ("bytes=-10", Wanted::Piece(90..100)),
            ("bytes=-500", Wanted::Piece(0..100)),
            ("bytes=100-", Wanted::Nothing),
            ("bytes=100-200", Wanted::Nothing),
            ("bytes=99999999999999999999999999-", Wanted::Nothing),
            ("bytes=-0", Wanted::Nothing),
            ("bytes=9-5", Wanted::Everything),
            ("bytes=0-1,5-6", Wanted::Everything),
            ("bytes=-", Wanted::Everything),
            ("bytes=a-b", Wanted::Everything),
            ("bytes=+1-5", Wanted::Everything),
            ("bytes", Wanted::Everything),
            ("items=0-1", Wanted::Everything),
        ] {
            assert_eq!(wanted(range, 100), piece, "{range}");
        }
    }

    #[tokio::test]
    async fn a_player_gets_the_piece_it_asks_for() {
        let all = FILM.len();
        for (range, piece) in [
            ("bytes=0-1".to_owned(), 0..2),
            (format!("bytes=0-{}", all - 1), 0..all),
            ("bytes=1000-".to_owned(), 1000..all),
        ] {
            let got = ask(Method::GET, &[(header::RANGE, &range)]).await;
            assert_eq!(got.status, 206, "{range}");
            let said = format!("bytes {}-{}/{all}", piece.start, piece.end - 1);
            assert_eq!(got.headers["content-range"], said);
            assert_eq!(got.headers["accept-ranges"], "bytes");
            assert_eq!(got.headers["content-type"], "video/mp4");
            assert_eq!(got.body, FILM[piece]);
        }
    }

    #[tokio::test]
    async fn without_a_range_everything_comes_and_behind_the_end_nothing() {
        let whole = ask(Method::GET, &[]).await;
        assert_eq!((whole.status, &whole.body[..]), (200, FILM));
        assert!(!whole.headers.contains_key("content-range"));
        assert_eq!(whole.headers["accept-ranges"], "bytes");
        let head = ask(Method::HEAD, &[(header::RANGE, "bytes=0-1")]).await;
        assert_eq!(head.status, 200);
        let behind = format!("bytes={}-", FILM.len());
        let got = ask(Method::GET, &[(header::RANGE, &behind)]).await;
        assert_eq!((got.status, got.body.len()), (416, 0));
        let said = format!("bytes */{}", FILM.len());
        assert_eq!(got.headers["content-range"], said);
    }

    #[tokio::test]
    async fn another_version_comes_whole() {
        let tag = ask(Method::GET, &[]).await.headers["etag"].clone();
        let tag = tag.to_str().expect("a tag");
        for (tag, status) in [(tag, 206), ("\"another\"", 200)] {
            let asked = [(header::RANGE, "bytes=5-9"), (header::IF_RANGE, tag)];
            assert_eq!(ask(Method::GET, &asked).await.status, status, "{tag}");
        }
    }

    #[test]
    fn no_piece_is_a_copy() {
        let mut sending = Sending(FILM);
        let mut context = Context::from_waker(std::task::Waker::noop());
        let mut from = FILM.as_ptr();
        while let Poll::Ready(Some(Ok(part))) = Pin::new(&mut sending).poll_frame(&mut context) {
            let part = part.into_data().expect("data");
            assert_eq!(part.as_ptr(), from);
            assert!(part.len() <= PART_BYTES);
            from = part.as_ptr_range().end;
        }
        assert_eq!(from, FILM.as_ptr_range().end);
    }
}
