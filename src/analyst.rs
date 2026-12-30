//! The background task that sends waiting requests to the model, a few at a
//! time, and stores what comes back.

use std::collections::VecDeque;
use std::pin::pin;
use std::sync::Arc;
use std::time::Duration;

use jiff::Timestamp;
use jiff::tz::TimeZone;
use tokio::sync::{Notify, watch};
use tokio::task::{JoinError, JoinSet};
use tokio::time::{sleep, timeout};

use crate::claude::Claude;
use crate::error::AppError;
use crate::estimate::{Estimate, Failure};
use crate::store::{Budget, CallResult, EndedCall, Job, JobId, Next, SharedStore, Store};

const CALLS_AT_ONCE: usize = 2;
/// How long calls may go on after the server is asked to stop. An answer
/// that comes later was paid for in vain.
const GRACE: Duration = Duration::from_secs(5);

/// Pauses after an error of the database, each twice as long as the last.
const FIRST_PAUSE: Duration = Duration::from_secs(1);
const LONGEST_PAUSE: Duration = Duration::from_secs(10);

/// Tells the analyst that something new waits.
#[derive(Clone, Default)]
pub struct Bell(Arc<Notify>);

impl Bell {
    pub fn ring(&self) {
        self.0.notify_one();
    }
}

/// Tells everybody who waits for an estimate that some of them are over.
#[derive(Clone)]
pub struct News(watch::Receiver<()>);

impl News {
    /// From now on: what is over already is to be looked for after this.
    pub fn begin(&mut self) {
        self.0.mark_unchanged();
    }

    /// Something is over since `begin`. Never, when nobody works any more.
    pub async fn some(&mut self) {
        if self.0.changed().await.is_err() {
            std::future::pending::<()>().await;
        }
    }
}

pub struct Analyst {
    news: watch::Sender<()>,
    store: SharedStore,
    /// Without it every request fails at once.
    claude: Option<Arc<Claude>>,
    bell: Bell,
    time_zone: TimeZone,
    /// How many requests a day an account without its own limit may make.
    usual_limit: u32,
}

impl Analyst {
    pub fn new(
        store: SharedStore,
        claude: Option<Claude>,
        time_zone: TimeZone,
        usual_limit: u32,
    ) -> Self {
        Self {
            store,
            claude: claude.map(Arc::new),
            bell: Bell::default(),
            news: watch::Sender::new(()),
            time_zone,
            usual_limit,
        }
    }

    pub fn news(&self) -> News {
        News(self.news.subscribe())
    }

    pub fn bell(&self) -> Bell {
        self.bell.clone()
    }

    /// Works until `stop` resolves.
    pub async fn run(self, stop: impl Future<Output = ()>) {
        let mut stop = pin!(stop);
        let mut calls = JoinSet::new();
        let mut answers = Answers::default();
        let mut pause = FIRST_PAUSE;
        loop {
            let some = !answers.0.is_empty();
            let stored = answers.store(&self.store);
            if some {
                self.news.send_replace(());
            }
            let started = self.start_calls(&mut calls);
            // Nobody rings again for what waits already.
            let failed = !(stored && started);
            let wait = pause;
            pause = if failed {
                (pause * 2).min(LONGEST_PAUSE)
            } else {
                FIRST_PAUSE
            };
            tokio::select! {
                () = &mut stop => break,
                () = self.bell.0.notified() => {}
                () = sleep(wait), if failed => {}
                Some(answer) = calls.join_next(), if !calls.is_empty() => answers.add(answer),
            }
        }
        // At once, not after a pause: the time may run out.
        answers.store(&self.store);
        self.news.send_replace(());
        let last = async {
            while let Some(answer) = calls.join_next().await {
                answers.add(answer);
                answers.store(&self.store);
                self.news.send_replace(());
            }
        };
        if timeout(GRACE, last).await.is_err() {
            tracing::warn!("stopped before the model answered");
        }
        if !answers.store_for_the_last_time(&self.store) {
            tracing::error!("stopped with an estimate that could not be stored");
        }
    }

    /// Sends what waits while there is a place, and refuses what may not be
    /// sent any more also without one. Returns whether the queue could be read.
    fn start_calls(&self, calls: &mut JoinSet<Answer>) -> bool {
        if calls.len() >= CALLS_AT_ONCE {
            return self.refuse_waiting();
        }
        while calls.len() < CALLS_AT_ONCE {
            match self.next_job() {
                Ok(Next { job, refused }) => {
                    if refused {
                        self.news.send_replace(());
                    }
                    let Some(job) = job else { break };
                    calls.spawn(answer(self.claude.clone(), job, self.time_zone.clone()));
                }
                Err(error) => {
                    tracing::error!(%error, "cannot read waiting requests");
                    return false;
                }
            }
        }
        true
    }

    fn refuse_waiting(&self) -> bool {
        let store = self.store.lock();
        match store.and_then(|store| store.refuse_waiting(self.usual_limit)) {
            Ok(refused) => {
                if refused {
                    self.news.send_replace(());
                }
                true
            }
            Err(error) => {
                tracing::error!(%error, "cannot refuse waiting requests");
                false
            }
        }
    }

    fn next_job(&self) -> Result<Next, AppError> {
        let now = Timestamp::now();
        let budget = Budget {
            day: now.to_zoned(self.time_zone.clone()).date(),
            limit: self.usual_limit,
        };
        let sent = self.claude.is_some().then_some(now.as_second());
        self.store.lock()?.next_job(budget, sent)
    }
}

struct Answer {
    id: JobId,
    outcome: Result<Estimate, Failure>,
    /// What it cost. `None` when nobody was asked.
    call: Option<EndedCall>,
}

async fn answer(claude: Option<Arc<Claude>>, job: Job, time_zone: TimeZone) -> Answer {
    let Some(claude) = claude else {
        return Answer {
            id: job.id,
            outcome: Err(Failure::Disabled),
            call: None,
        };
    };
    let reply = claude.estimate(job.request).await;
    let now = Timestamp::now();
    let result = match (&reply.outcome, reply.paid) {
        (_, None) => CallResult::Failed,
        (Ok(_), Some(paid)) => CallResult::Used(paid),
        (Err(_), Some(paid)) => CallResult::Unusable(paid),
    };
    Answer {
        outcome: reply.outcome,
        call: job.id.call.map(|id| EndedCall {
            id,
            result,
            ended: now.as_second(),
            day: now.to_zoned(time_zone).date(),
        }),
        id: job.id,
    }
}

impl Answer {
    /// What it cost first and by itself: that holds whatever happens with the
    /// estimate, and once more it changes nothing. Returns whether somebody
    /// still wanted it.
    fn store(&self, store: &Store) -> Result<bool, AppError> {
        if let Some(call) = &self.call {
            store.end_model_call(call)?;
        }
        store.finish_job(&self.id, &self.outcome)
    }
}

/// Answers that are not stored yet. They were paid for, so they are kept
/// until the database takes them.
#[derive(Default)]
struct Answers(VecDeque<Answer>);

impl Answers {
    fn add(&mut self, answer: Result<Answer, JoinError>) {
        match answer {
            // Before those that failed: their error may be only their own.
            Ok(answer) => self.0.push_front(answer),
            Err(error) => tracing::error!(%error, "a call of the model broke"),
        }
    }

    /// Returns whether nothing is left. The first error ends it: each attempt
    /// may block everybody for a second.
    fn store(&mut self, store: &SharedStore) -> bool {
        while let Some(answer) = self.0.pop_front() {
            let stored = store.lock().and_then(|store| answer.store(&store));
            match stored {
                Ok(true) => {}
                Ok(false) => {
                    tracing::info!("an estimate came for something changed or deleted meanwhile");
                }
                Err(error) => {
                    tracing::error!(%error, "an estimate was not stored yet");
                    self.0.push_back(answer);
                    return false;
                }
            }
        }
        true
    }

    /// Every one gets its turn, whatever happens to the others.
    fn store_for_the_last_time(&mut self, store: &SharedStore) -> bool {
        (0..=self.0.len()).any(|_| self.store(store))
    }
}
