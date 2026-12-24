//! Puts the parts together: the web, the analyst and the cleaning.

use std::path::Path;
use std::time::Duration;

use axum::Router;
use jiff::Timestamp;
use jiff::tz::TimeZone;
use tokio::time::sleep;

use crate::analyst::Analyst;
use crate::auth::{self, Auth};
use crate::claude::Claude;
use crate::cleaning::{self, Cleaning};
use crate::config::Config;
use crate::error::AppError;
use crate::http;
use crate::lookup::Lookup;
use crate::open_food_facts::OpenFoodFacts;
use crate::password;
use crate::store::{SharedStore, Store};

/// A ready app. Nothing runs until its parts are used.
pub struct Service {
    pub router: Router,
    /// Makes the first account; `None` when there is one.
    pub setup_code: Option<String>,
    pub background: Background,
}

/// The work that goes on besides answering requests.
pub struct Background {
    analyst: Analyst,
    store: SharedStore,
    cleaning: Cleaning,
    time_zone: TimeZone,
}

impl Service {
    pub fn new(config: Config) -> Result<Self, AppError> {
        let store = Store::open(&config.database)?;
        let interrupted = store.fail_interrupted()?;
        if interrupted > 0 {
            tracing::warn!(interrupted, "estimates were interrupted by the last stop");
        }
        let store = SharedStore::new(store);
        let auth = Auth::new(store.clone())?;
        let setup_code = auth.setup_code()?;
        let claude = config.analysis.clone().map(Claude::new).transpose();
        let analyst = Analyst::new(store.clone(), claude.map_err(AppError::Internal)?);
        let (bell, news) = (analyst.bell(), analyst.news());
        let products = config.products.clone().map(OpenFoodFacts::new).transpose();
        let lookup = Lookup::new(store.clone(), products.map_err(AppError::Internal)?);
        let background = Background {
            analyst,
            cleaning: Cleaning::new(&config.database),
            store: store.clone(),
            time_zone: config.time_zone.clone(),
        };
        Ok(Self {
            router: http::router(config, store, auth, bell, news, lookup),
            setup_code,
            background,
        })
    }
}

impl Background {
    /// Works until `stop` resolves, and a little longer to finish.
    pub async fn run(mut self, stop: impl Future<Output = ()>) {
        let clean = async {
            let mut has_run = false;
            loop {
                let now = Timestamp::now();
                if self.cleaning.is_due(now.as_second(), has_run) {
                    let today = now.to_zoned(self.time_zone.clone()).date();
                    let store = self.store.lock();
                    match store.and_then(|store| store.clean_up(now.as_second(), today)) {
                        Ok(()) => self.cleaning.done(now.as_second()),
                        Err(error) => tracing::error!(%error, "old data were not deleted"),
                    }
                }
                sleep(Duration::from_secs(cleaning::EVERY)).await;
                has_run = true;
            }
        };
        tokio::select! {
            () = self.analyst.run(stop) => {}
            () = clean => {}
        }
    }
}

/// Gives the account of this name a new random password and logs it out
/// everywhere; the second step of logging in is off then. For an administrator
/// who forgot theirs.
pub fn reset_password(database: &Path, name: &str) -> Result<String, AppError> {
    // Opening would make an empty database.
    if !database.exists() {
        return Err(AppError::invalid("Databáze neexistuje."));
    }
    let store = Store::open(database)?;
    let known = store
        .credentials(name.trim())?
        .ok_or_else(|| AppError::invalid("Účet s tímhle jménem neexistuje."))?;
    let password = auth::random_hex::<8>()?;
    let hash = password::hash(&password)?;
    store.atomically(|store| {
        store.set_password(known.account.id, &hash, None)?;
        store.remove_second_step(known.account.id)
    })?;
    Ok(password)
}
