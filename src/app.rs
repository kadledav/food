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
use crate::google::{self, Google};
use crate::http;
use crate::lookup::Lookup;
use crate::open_food_facts::OpenFoodFacts;
use crate::password;
use crate::store::{Account, Role, SharedStore, Store};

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
        let now = Timestamp::now();
        let today = now.to_zoned(config.time_zone.clone()).date();
        store.start_counting(today)?;
        let interrupted = store.fail_interrupted()?;
        if interrupted > 0 {
            tracing::warn!(interrupted, "estimates were interrupted by the last stop");
        }
        let store = SharedStore::new(store);
        let only_google = config.google.as_ref().is_some_and(|google| google.only);
        let auth = Auth::new(store.clone(), only_google)?;
        auth.end_password_sessions()?;
        if config.google.is_some() {
            tell_about_google(&config.public_hosts, &auth)?;
        }
        let google = config.google.clone().map(Google::new).transpose()?;
        let setup_code = auth.setup_code()?;
        let claude = config.analysis.clone().map(Claude::new).transpose();
        let analyst = Analyst::new(
            store.clone(),
            claude.map_err(AppError::Internal)?,
            config.time_zone.clone(),
            config.daily_analyses,
        );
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
            router: http::router(config, store, auth, google, bell, news, lookup),
            setup_code,
            background,
        })
    }
}

/// What whoever runs the app has to know about it.
fn tell_about_google(public_hosts: &[String], auth: &Auth) -> Result<(), AppError> {
    let addresses: Vec<_> = public_hosts
        .iter()
        .filter_map(|host| google::back_to(host))
        .collect();
    let (addresses, only) = (addresses.join(" "), auth.is_only_google());
    tracing::info!(only, "login by Google; its redirect addresses: {addresses}");
    if auth.is_stuck()? {
        tracing::warn!(
            "NO ADMINISTRATOR HAS LOGGED IN BY GOOGLE YET, and FOOD_LOGIN=google allows nothing \
             else. See who is invited with: /food google, invite with: /food google NAME E-MAIL"
        );
    }
    Ok(())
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

/// What a command on the server gave back to an account besides a way in:
/// another administrator may have taken it away.
pub struct Restored {
    pub was_blocked: bool,
    pub became_admin: bool,
    pub is_admin: bool,
}

/// To be run atomically.
fn restore(store: &Store, before: &Account, is_admin: bool) -> Result<Restored, AppError> {
    let after = store.restore_account(before.id, is_admin)?;
    Ok(Restored {
        was_blocked: before.blocked,
        became_admin: after.role != before.role,
        is_admin: after.role == Role::Admin,
    })
}

/// Gives the account of this name a new random password and logs it out
/// everywhere; its Google and the second step of logging in are off then. A
/// blocked one is let in again, with `is_admin` as an administrator. For an
/// administrator who forgot theirs or was shut out.
pub fn reset_password(
    database: &Path,
    name: &str,
    is_admin: bool,
) -> Result<(String, Restored), AppError> {
    let (store, account) = known(database, name)?;
    let password = auth::random_hex::<8>()?;
    let hash = password::hash(&password)?;
    let restored = store.atomically(|store| {
        auth::reset_login(store, account.id, &hash)?;
        restore(store, &account, is_admin)
    })?;
    Ok((password, restored))
}

/// The database and the account of this name in it.
fn known(database: &Path, name: &str) -> Result<(Store, Account), AppError> {
    let store = existing(database)?;
    let known = store
        .credentials(name.trim())?
        .ok_or_else(|| AppError::invalid("Účet s tímhle jménem neexistuje."))?;
    Ok((store, known.account))
}

fn existing(database: &Path) -> Result<Store, AppError> {
    // Opening would make an empty database.
    if !database.exists() {
        return Err(AppError::invalid("Databáze neexistuje."));
    }
    Store::open(database)
}

/// Lets the Google account with this address open the account of this name,
/// instead of whatever it had, logs the account out everywhere and ends its keys
/// for shortcuts. The second step is off then, as whoever does this may have lost
/// everything. A blocked one is let in again, with `is_admin` as an
/// administrator. Returns the address as it was understood.
pub fn invite_by_google(
    database: &Path,
    name: &str,
    email: &str,
    is_admin: bool,
) -> Result<(String, Restored), AppError> {
    let email = auth::checked_email(email)?;
    let (store, account) = known(database, name)?;
    let now = Timestamp::now().as_second();
    let restored = store.atomically(|store| {
        let holder = store.holder_of_google(&email)?;
        if let Some(holder) = holder.filter(|holder| holder.id != account.id) {
            return Err(held_by(&email, &holder));
        }
        store.shut_out(account.id, None)?;
        auth::replace_google(store, account.id, Some(&email), now)?;
        store.remove_second_step(account.id)?;
        restore(store, &account, is_admin)
    })?;
    Ok((email, restored))
}

/// Only for the commands: a page never says who has an account here. The name
/// is not put into the command, as it may mean something to a shell.
fn held_by(email: &str, holder: &Account) -> AppError {
    let mut text = format!(
        "E-mail {email} už má účet „{}“. Napiš k němu nejdřív jiný: /food google JMÉNO JINÝ-E-MAIL. \
         Tím se ten účet všude odhlásí, pak zkus tenhle příkaz znovu.",
        holder.name
    );
    if holder.blocked {
        text.push_str(
            " Pozor, je zablokovaný a příkaz ho odblokuje, zablokuj ho pak zas v Účtech.",
        );
    }
    AppError::conflict(text)
}

/// Who may log in by Google, a line for each account.
pub fn google_accounts(database: &Path) -> Result<String, AppError> {
    let store = existing(database)?;
    let now = Timestamp::now().as_second();
    let lines = store.accounts_with_google()?;
    let lines = lines.into_iter().map(|(account, google)| {
        let role = match account.role {
            Role::Admin => ", správce",
            Role::User => "",
        };
        let blocked = if account.blocked {
            ", zablokovaný"
        } else {
            ""
        };
        let google = match google {
            Some(google) if google.used => google.email,
            Some(google) if google.ends.is_some_and(|ends| ends <= now) => {
                format!("{} (pozvánka vypršela, zadej ji znovu)", google.email)
            }
            Some(google) => format!("{} (ještě se nepřihlásil)", google.email),
            None => "bez Googlu".to_owned(),
        };
        format!("{}{role}{blocked}: {google}\n", account.name)
    });
    let mut text: String = lines.collect();
    if !store.has_google_admin()? {
        text.push_str(
            "Přes Google se ještě nepřihlásil žádný správce. Pozveš ho takhle: \
             /food google JMÉNO E-MAIL\n",
        );
    }
    Ok(text)
}
