//! The background task that sends waiting requests to the model, a few at a
//! time, and stores what comes back.

use std::pin::pin;
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::Notify;
use tokio::task::JoinSet;
use tokio::time::timeout;

use crate::claude::Claude;
use crate::error::AppError;
use crate::estimate::Failure;
use crate::store::{Job, SharedStore};

const CALLS_AT_ONCE: usize = 2;
/// How long calls may go on after the server is asked to stop. An answer
/// that comes later was paid for in vain.
const GRACE: Duration = Duration::from_secs(5);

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
        loop {
            while calls.len() < CALLS_AT_ONCE {
                match self.next_job() {
                    Ok(Some(job)) => {
                        calls.spawn(answer(self.store.clone(), self.claude.clone(), job));
                    }
                    Ok(None) => break,
                    Err(error) => {
                        tracing::error!(%error, "cannot read waiting requests");
                        break;
                    }
                }
            }
            tokio::select! {
                () = &mut stop => break,
                () = self.bell.0.notified() => {}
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
    let stored = store
        .lock()
        .and_then(|store| store.finish_job(job.id, outcome));
    match stored {
        Ok(true) => {}
        Ok(false) => tracing::info!("an estimate came for something changed or deleted meanwhile"),
        Err(error) => tracing::error!(%error, "an estimate was not stored"),
    }
}
