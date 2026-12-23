//! The background task that sends waiting requests to the model, a few at a
//! time, and stores what comes back.

use std::pin::pin;
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::Notify;
use tokio::task::JoinSet;
use tokio::time::{sleep, timeout};

use crate::claude::Claude;
use crate::error::AppError;
use crate::estimate::Failure;
use crate::store::{Job, SharedStore};

const CALLS_AT_ONCE: usize = 2;
/// How long calls may go on after the server is asked to stop. An answer
/// that comes later was paid for in vain.
const GRACE: Duration = Duration::from_secs(5);

/// Pauses after an error of the database, each twice as long as the last.
const FIRST_PAUSE: Duration = Duration::from_secs(1);
const LONGEST_PAUSE: Duration = Duration::from_secs(60);

/// Tells the analyst that something new waits.
#[derive(Clone, Default)]
pub struct Bell(Arc<Notify>);

impl Bell {
    pub fn ring(&self) {
        self.0.notify_one();
    }
}

pub struct Analyst {
    store: SharedStore,
    /// Without it every request fails at once.
    claude: Option<Arc<Claude>>,
    bell: Bell,
}

impl Analyst {
    pub fn new(store: SharedStore, claude: Option<Claude>) -> Self {
        Self {
            store,
            claude: claude.map(Arc::new),
            bell: Bell::default(),
        }
    }

    pub fn bell(&self) -> Bell {
        self.bell.clone()
    }

    /// Works until `stop` resolves.
    pub async fn run(self, stop: impl Future<Output = ()>) {
        let mut stop = pin!(stop);
        let mut calls = JoinSet::new();
        let mut pause = FIRST_PAUSE;
        loop {
            // Nobody rings again for what waits already.
            let mut failed = false;
            while calls.len() < CALLS_AT_ONCE {
                match self.next_job() {
                    Ok(Some(job)) => {
                        calls.spawn(answer(self.store.clone(), self.claude.clone(), job));
                    }
                    Ok(None) => break,
                    Err(error) => {
                        tracing::error!(%error, "cannot read waiting requests");
                        failed = true;
                        break;
                    }
                }
            }
            let wait = pause;
            pause = if failed { longer(pause) } else { FIRST_PAUSE };
            tokio::select! {
                () = &mut stop => break,
                () = self.bell.0.notified() => {}
                () = sleep(wait), if failed => {}
                Some(_) = calls.join_next(), if !calls.is_empty() => {}
            }
        }
        if timeout(GRACE, async { while calls.join_next().await.is_some() {} })
            .await
            .is_err()
        {
            tracing::warn!("stopped before the model answered");
        }
    }

    fn next_job(&self) -> Result<Option<Job>, AppError> {
        self.store.lock()?.next_job()
    }
}

async fn answer(store: SharedStore, claude: Option<Arc<Claude>>, job: Job) {
    let outcome = match claude {
        Some(claude) => claude.estimate(job.request).await,
        None => Err(Failure::Disabled),
    };
    // It was paid for, so it is kept until the database takes it.
    let mut pause = FIRST_PAUSE;
    loop {
        let stored = store
            .lock()
            .and_then(|store| store.finish_job(job.id, &outcome));
        match stored {
            Ok(true) => return,
            Ok(false) => {
                tracing::info!("an estimate came for something changed or deleted meanwhile");
                return;
            }
            Err(error) => tracing::error!(%error, "an estimate was not stored yet"),
        }
        sleep(pause).await;
        pause = longer(pause);
    }
}

fn longer(pause: Duration) -> Duration {
    (pause * 2).min(LONGEST_PAUSE)
}
