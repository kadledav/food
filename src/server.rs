//! Connections and their limits: how many, for how long, and how they end.
//!
//! Everything runs on one thread and no request waits for anything but its
//! client (an upload also for the uploads before it, a shortcut for an
//! estimate), so an open connection
//! that is not being served right now is only memory and a file descriptor.
//! That makes the cap simple: when it is reached, a new connection replaces
//! the one that has been quiet longest. Unfinished or silent connections
//! therefore cannot keep anybody out.

use std::io;
use std::pin::{Pin, pin};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll, ready};
use std::time::Duration;

use axum::Router;
use axum::extract::Request;
use hyper::body::Incoming;
use hyper::server::conn::http1;
use hyper::service::{Service, service_fn};
use hyper_util::rt::TokioIo;
use hyper_util::server::graceful::{GracefulConnection, GracefulShutdown};
use hyper_util::service::TowerToHyperService;
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::{AbortHandle, JoinSet, yield_now};
use tokio::time::{Instant, sleep, sleep_until, timeout};

/// Largest request head, and how much of a body is read at once.
const BUFFER_BYTES: usize = 16 * 1024;

#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub connections: usize,
    /// From the first byte of a request to the end of its head; also how
    /// long a new connection may stay silent.
    pub head: Duration,
    /// From the first byte of a request until its answer is sent. An answer
    /// sent in parts has this long for each of them.
    pub request: Duration,
    /// For waiting in a `Queue`, and for what is received or sent after it.
    pub upload: Duration,
    /// Without any data of it moving.
    pub pause: Duration,
    /// The same while somebody waits in the queue. All of it then has
    /// `request` more.
    pub stall: Duration,
    /// Between two requests. Longer than reverse proxies keep an idle
    /// connection (about 90 s), so that they never reuse a closed one.
    pub idle: Duration,
    /// For the requests still open when the server stops.
    pub shutdown: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            connections: 64,
            head: Duration::from_secs(10),
            request: Duration::from_secs(30),
            upload: Duration::from_secs(180),
            pause: Duration::from_secs(40),
            stall: Duration::from_secs(5),
            idle: Duration::from_secs(120),
            shutdown: Duration::from_secs(3),
        }
    }
}

/// Serves `app` until `stop` resolves.
pub async fn serve(
    listener: TcpListener,
    app: Router,
    limits: Limits,
    stop: impl Future<Output = ()>,
) {
    let graceful = GracefulShutdown::new();
    let mut connections = Connections::default();
    let mut stop = pin!(stop);
    loop {
        let accepted = tokio::select! {
            accepted = listener.accept() => accepted,
            () = &mut stop => break,
        };
        match accepted {
            Ok((stream, _)) => {
                connections.make_room(limits.connections);
                let activity = Arc::new(Activity::new());
                let served = graceful.watch(connection(stream, app.clone(), &activity));
                connections.add(within_limits(served, activity.clone(), limits), activity);
                // Even in a flood every connection gets its turn.
                yield_now().await;
            }
            Err(error) => {
                tracing::warn!(%error, "a connection was not accepted");
                sleep(Duration::from_millis(100)).await;
            }
        }
    }
    drop(listener);
    if timeout(limits.shutdown, graceful.shutdown()).await.is_err() {
        tracing::warn!("closing connections that did not finish in time");
    }
}

/// The open connections; dropping it closes them.
#[derive(Default)]
struct Connections {
    tasks: JoinSet<()>,
    open: Vec<(AbortHandle, Arc<Activity>)>,
}

impl Connections {
    fn add(
        &mut self,
        connection: impl Future<Output = ()> + Send + 'static,
        activity: Arc<Activity>,
    ) {
        self.open.push((self.tasks.spawn(connection), activity));
    }

    /// Closes the longest quiet connection when there are `max` of them.
    fn make_room(&mut self, max: usize) {
        while self.tasks.try_join_next().is_some() {}
        self.open.retain(|(task, _)| !task.is_finished());
        if self.open.len() < max {
            return;
        }
        let quietest = (0..self.open.len()).min_by_key(|&n| self.open[n].1.state().moved);
        if let Some(n) = quietest {
            self.open.swap_remove(n).0.abort();
        }
    }
}

fn connection(
    stream: TcpStream,
    app: Router,
    activity: &Arc<Activity>,
) -> impl GracefulConnection<Error = hyper::Error> + Send + use<> {
    let stream = Watched {
        stream,
        activity: activity.clone(),
    };
    let app = TowerToHyperService::new(app);
    let activity = activity.clone();
    let service = service_fn(move |mut request: Request<Incoming>| {
        activity.head_complete();
        request.extensions_mut().insert(Pace(activity.clone()));
        let answer = app.call(request);
        let activity = activity.clone();
        async move {
            let answer = answer.await;
            activity.answering();
            answer
        }
    });
    http1::Builder::new()
        .max_buf_size(BUFFER_BYTES)
        .serve_connection(TokioIo::new(stream), service)
}

/// Drives a connection until it ends or takes too long.
async fn within_limits(
    served: impl Future<Output = hyper::Result<()>>,
    activity: Arc<Activity>,
    limits: Limits,
) {
    let mut served = pin!(served);
    let mut timer = pin!(sleep_until(activity.state().deadline(&limits)));
    let mut last_look = None;
    std::future::poll_fn(|cx| {
        if let Poll::Ready(result) = served.as_mut().poll(cx) {
            if let Err(error) = result {
                tracing::debug!(%error, "a connection ended early");
            }
            return Poll::Ready(());
        }
        // Whatever happens on the connection happens in the poll above. Only
        // a queue may grow without it, so the timer looks at it regularly.
        loop {
            let state = activity.state();
            let deadline = state.deadline(&limits);
            if deadline <= Instant::now() {
                // The only thread may have computed for somebody else until now,
                // and the poll above knows only what came before that. After
                // `yield_now` the runtime has looked at the sockets again.
                let look = last_look.get_or_insert_with(|| Box::pin(yield_now()));
                return look.as_mut().poll(cx);
            }
            last_look = None;
            let look = match state.stage {
                Stage::Receiving(..) | Stage::Sending(..) => {
                    deadline.min(Instant::now() + limits.stall / 5)
                }
                _ => deadline,
            };
            // A timer set anew at every poll would never fire.
            if timer.deadline() > look || timer.is_elapsed() {
                timer.as_mut().reset(look);
            }
            ready!(timer.as_mut().poll(cx));
        }
    })
    .await;
}

/// Those who wait until others received or sent something large.
#[derive(Clone, Default)]
pub struct Queue(Arc<Mutex<Waiting>>);

#[derive(Default)]
struct Waiting {
    count: usize,
    /// Since when there has been anybody.
    since: Option<Instant>,
}

/// Somebody waits in the queue as long as this lives.
struct InQueue<'a>(&'a Queue);

impl Queue {
    fn lock(&self) -> MutexGuard<'_, Waiting> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn join(&self) -> InQueue<'_> {
        let mut waiting = self.lock();
        waiting.count += 1;
        waiting.since.get_or_insert_with(Instant::now);
        InQueue(self)
    }

    fn since(&self) -> Option<Instant> {
        self.lock().since
    }
}

impl Drop for InQueue<'_> {
    fn drop(&mut self) {
        let mut waiting = self.0.lock();
        waiting.count -= 1;
        if waiting.count == 0 {
            waiting.since = None;
        }
    }
}

/// Comes with every request, for a handler of large bodies and answers.
#[derive(Clone)]
pub struct Pace(Arc<Activity>);

impl Pace {
    /// Waits in the queue for `turn`, and gives the time for the body only
    /// from then on: the wait was not the fault of this client.
    pub async fn wait_for<T>(&self, queue: &Queue, turn: impl Future<Output = T>) -> T {
        self.0.enter(Stage::Queued(Instant::now()));
        let place = queue.join();
        let turn = turn.await;
        drop(place);
        self.0
            .enter(Stage::Receiving(Instant::now(), queue.clone()));
        turn
    }

    /// The rest of a body begins that nobody else waits for: it has the time of
    /// an upload.
    pub fn receiving(&self) {
        self.0
            .enter(Stage::Receiving(Instant::now(), Queue::default()));
    }

    /// The body is here: nobody in the queue waits for this client any more,
    /// and the answer has the time of a usual request.
    pub fn received(&self) {
        self.0.enter(Stage::Handling(Instant::now()));
    }

    /// One time for all parts of the answer until its last one, which is when
    /// the result has to be dropped. A reader who stops, and one too slow for
    /// those in the queue, loses the connection.
    pub fn one_time(&self, queue: &Queue) -> OneTime {
        self.0.enter(Stage::Sending(Instant::now(), queue.clone()));
        OneTime(self.0.clone())
    }
}

/// See `Pace::one_time`.
pub struct OneTime(Arc<Activity>);

impl Drop for OneTime {
    fn drop(&mut self) {
        self.0.enter(Stage::Answering(Instant::now()));
    }
}

/// What a connection is doing, shared by its stream and its service, which
/// report it, and by the timer and the cap, which act on it.
struct Activity(Mutex<State>);

#[derive(Clone)]
struct State {
    stage: Stage,
    /// A request was answered before.
    answered: bool,
    /// The last time any data moved.
    moved: Instant,
}

/// The instants are the first byte of the request, or when its time started
/// again.
#[derive(Clone)]
enum Stage {
    /// For the next request, or for the first one.
    Waiting,
    Head(Instant),
    Handling(Instant),
    /// In the queue before the body is received.
    Queued(Instant),
    /// The body, for which those in the queue wait.
    Receiving(Instant, Queue),
    Answering(Instant),
    /// A large answer, for which those in the queue wait.
    Sending(Instant, Queue),
}

impl State {
    fn deadline(&self, limits: &Limits) -> Instant {
        match &self.stage {
            Stage::Waiting if self.answered => self.moved + limits.idle,
            Stage::Waiting => self.moved + limits.head,
            Stage::Head(start) => *start + limits.head,
            Stage::Handling(start) | Stage::Answering(start) => *start + limits.request,
            Stage::Queued(start) => *start + limits.upload,
            Stage::Receiving(start, queue) | Stage::Sending(start, queue) => {
                let moved = self.moved.max(*start);
                let patient = (*start + limits.upload).min(moved + limits.pause);
                let Some(since) = queue.since() else {
                    return patient;
                };
                let since = since.max(*start);
                patient
                    .min(since + limits.request)
                    .min(moved.max(since) + limits.stall)
            }
        }
    }
}

impl Activity {
    fn new() -> Self {
        Self(Mutex::new(State {
            stage: Stage::Waiting,
            answered: false,
            moved: Instant::now(),
        }))
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn state(&self) -> State {
        self.lock().clone()
    }

    fn received(&self) {
        let mut state = self.lock();
        state.moved = Instant::now();
        if let Stage::Waiting = state.stage {
            state.stage = Stage::Head(state.moved);
        }
    }

    fn head_complete(&self) {
        let mut state = self.lock();
        state.stage = Stage::Handling(match state.stage {
            Stage::Head(start) => start,
            // The request arrived together with the one before it.
            _ => Instant::now(),
        });
    }

    /// A part of handling a request begins.
    fn enter(&self, stage: Stage) {
        self.lock().stage = stage;
    }

    fn answering(&self) {
        let mut state = self.lock();
        let start = match state.stage {
            Stage::Handling(start) => start,
            // A new time for the answer: the one for the body may be over.
            Stage::Queued(_) | Stage::Receiving(..) => Instant::now(),
            _ => return,
        };
        state.stage = Stage::Answering(start);
    }

    fn sent(&self) {
        let mut state = self.lock();
        state.moved = Instant::now();
        // A photo is sent in parts, with a flush after each.
        if let Stage::Waiting = state.stage {
            state.stage = Stage::Answering(state.moved);
        }
    }

    /// Nothing is left to send. Before the answer this means nothing: hyper
    /// flushes also when there was nothing to send.
    fn flushed(&self) {
        let mut state = self.lock();
        if let Stage::Answering(_) = state.stage {
            state.stage = Stage::Waiting;
            state.answered = true;
        }
    }
}

/// A stream that reports to `activity` when data moves.
struct Watched {
    stream: TcpStream,
    activity: Arc<Activity>,
}

impl AsyncRead for Watched {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let before = buf.filled().len();
        ready!(Pin::new(&mut self.stream).poll_read(cx, buf))?;
        if buf.filled().len() > before {
            self.activity.received();
        }
        Poll::Ready(Ok(()))
    }
}

impl AsyncWrite for Watched {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        let sent = ready!(Pin::new(&mut self.stream).poll_write(cx, buf))?;
        self.activity.sent();
        Poll::Ready(Ok(sent))
    }

    fn poll_write_vectored(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        bufs: &[io::IoSlice<'_>],
    ) -> Poll<io::Result<usize>> {
        let sent = ready!(Pin::new(&mut self.stream).poll_write_vectored(cx, bufs))?;
        self.activity.sent();
        Poll::Ready(Ok(sent))
    }

    fn is_write_vectored(&self) -> bool {
        self.stream.is_write_vectored()
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        ready!(Pin::new(&mut self.stream).poll_flush(cx))?;
        self.activity.flushed();
        Poll::Ready(Ok(()))
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.stream).poll_shutdown(cx)
    }
}
