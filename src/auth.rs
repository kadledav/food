//! Logging in: passwords, sessions, known devices and the first account.

mod google;
mod proof;
mod second_step;

use std::sync::{Arc, Mutex, MutexGuard};

use serde::Deserialize;
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
use tokio::sync::Semaphore;

use crate::error::AppError;
use crate::password;
use crate::store::{Account, Credentials, Role, Session, SharedStore, Store, name_key};
use crate::text::{fits, tidy};
use crate::throttle::{Source, Throttle};

pub use google::{checked_email, replace as replace_google};
pub use proof::Proof;
pub use second_step::{RecoveryCodes, State as SecondStepState};

/// A device stays logged in this long after it was last used, and is known
/// for as long after a login.
pub const SESSION_SECONDS: i64 = 180 * 24 * 3600;
const MAX_NAME_CHARS: usize = 40;
/// Requests that may wait for the one hash computed at a time.
const MAX_WAITING: usize = 16;

pub struct Auth {
    store: SharedStore,
    hasher: Hasher,
    throttle: Mutex<Throttle>,
    /// While there is no account; whoever reads the log may make the first.
    setup_code: Mutex<Option<String>>,
    /// No passwords, see `google`.
    only_google: bool,
    proved_by_google: google::Proved,
}

/// How an account is to be, over the state with `revision`.
#[derive(Deserialize)]
pub struct AccountChange {
    revision: i64,
    role: Role,
    blocked: bool,
}

/// Of the own password.
#[derive(Deserialize)]
pub struct PasswordChange {
    old: String,
    new: String,
    /// Whoever knew the old one may have added a Google account of theirs.
    #[serde(default)]
    unlink_google: bool,
}

/// What a browser gets after logging in.
pub struct Login {
    pub session: String,
    pub device: String,
}

impl Auth {
    pub fn new(store: SharedStore, only_google: bool) -> Result<Self, AppError> {
        let setup_code = if store.lock()?.has_accounts()? {
            None
        } else {
            Some(random_hex::<10>()?)
        };
        Ok(Self {
            store,
            hasher: Hasher::new(),
            throttle: Mutex::default(),
            setup_code: Mutex::new(setup_code),
            only_google,
            proved_by_google: google::Proved::default(),
        })
    }

    /// The code that makes the first account, while there is none.
    pub fn setup_code(&self) -> Result<Option<String>, AppError> {
        Ok(lock(&self.setup_code)?.clone())
    }

    /// Makes the first account, an administrator, and logs in to it.
    pub async fn set_up(
        &self,
        code: &str,
        name: &str,
        password: &str,
        now: i64,
    ) -> Result<Login, AppError> {
        self.check_passwords()?;
        self.check_setup_code(code, now)?;
        let name = checked_name(name)?;
        let hash = self.new_hash(password).await?;
        self.store.lock()?.add_first_admin(&name, &hash, now)?;
        *lock(&self.setup_code)? = None;
        lock(&self.throttle)?.succeeded(&Source::Setup);
        let credentials = self
            .store
            .lock()?
            .credentials(&name)?
            .ok_or(AppError::NotFound)?;
        self.start_session(&credentials, None, now)
    }

    /// An attempt that has failed until `Source::Setup` is told otherwise.
    fn check_setup_code(&self, code: &str, now: i64) -> Result<(), AppError> {
        self.attempt(&Source::Setup, now)?;
        let expected = self
            .setup_code()?
            .ok_or_else(|| AppError::conflict("První účet už existuje. Přihlas se."))?;
        let given = Sha256::digest(code.trim().to_lowercase());
        if !bool::from(given.ct_eq(&Sha256::digest(expected))) {
            return Err(AppError::invalid(
                "Kód nesouhlasí. Najdeš ho v logu aplikace.",
            ));
        }
        Ok(())
    }

    /// `code` is of the second step, `None` when nobody was asked for one yet.
    /// `device` is the token of a device that was logged in before.
    pub async fn log_in(
        &self,
        name: &str,
        password: &str,
        code: Option<&str>,
        device: Option<&str>,
        now: i64,
    ) -> Result<Login, AppError> {
        self.check_passwords()?;
        let wrong = || AppError::invalid("Jméno nebo heslo nesouhlasí.");
        let name = tidy(name);
        if !fits(&name, MAX_NAME_CHARS) {
            return Err(wrong());
        }
        let source = self.source(&name, device, now)?;
        self.attempt(&source, now)?;
        let credentials = self.store.lock()?.credentials(&name)?;
        // An unknown name takes as long as a wrong password.
        let hash = credentials
            .as_ref()
            .map_or_else(password::unmatchable, |known| known.password.clone());
        let matches = self.hasher.matches(password, hash).await?;
        let Some(credentials) = credentials.filter(|_| matches) else {
            return Err(wrong());
        };
        if credentials.account.blocked {
            lock(&self.throttle)?.succeeded(&source);
            return Err(AppError::invalid("Tenhle účet je zablokovaný."));
        }
        let login = self.start_session(&credentials, code, now)?;
        // Not sooner: a right password alone must not bring new guesses of codes.
        lock(&self.throttle)?.succeeded(&source);
        Ok(login)
    }

    fn source(&self, name: &str, device: Option<&str>, now: i64) -> Result<Source, AppError> {
        if let Some(device) = device.map(digest)
            && self.store.lock()?.knows_device(name, &device, now)?
        {
            return Ok(Source::Device(device));
        }
        Ok(Source::Account(name_key(name)))
    }

    /// For who proved the password; the second step is checked here.
    fn start_session(
        &self,
        credentials: &Credentials,
        code: Option<&str>,
        now: i64,
    ) -> Result<Login, AppError> {
        self.store.lock()?.atomically(|store| {
            second_step::pass(store, credentials.account.id, code, now)?;
            open_session(store, credentials, now)
        })
    }

    /// The session of a token, if it is valid.
    pub fn session(&self, token: &str, now: i64) -> Result<Option<Session>, AppError> {
        self.store.lock()?.session(&digest(token), now)
    }

    /// Prolongs a session past its half, and says whether it did.
    pub fn prolong(&self, session: &Session, now: i64) -> Result<bool, AppError> {
        let old = session.expires - now < SESSION_SECONDS / 2;
        if old {
            self.store
                .lock()?
                .prolong_session(&session.digest, now + SESSION_SECONDS)?;
        }
        Ok(old)
    }

    pub fn log_out(&self, token: &str) -> Result<(), AppError> {
        self.store.lock()?.remove_session(&digest(token))
    }

    /// Logs the account out everywhere else. Returns the token by which this
    /// device stays known.
    pub fn log_out_others(&self, session: &Session, now: i64) -> Result<String, AppError> {
        self.store.lock()?.atomically(|store| {
            check_session(store, session, now)?;
            store.log_out(session.account.id, Some(&session.digest))?;
            know_again(store, session, now)
        })
    }

    /// Changes the own password; other devices are logged out. Returns the
    /// token by which this device stays known.
    pub async fn change_password(
        &self,
        session: &Session,
        change: &PasswordChange,
        now: i64,
    ) -> Result<String, AppError> {
        let PasswordChange {
            old,
            new,
            unlink_google,
        } = change;
        self.check_passwords()?;
        password::check_new(new)?;
        let source = Source::User(session.account.id);
        self.attempt(&source, now)?;
        let stored = self
            .store
            .lock()?
            .credentials(&session.account.name)?
            .ok_or(AppError::LoggedOut)?;
        if !self.hasher.matches(old, stored.password).await? {
            return Err(AppError::invalid("Současné heslo nesouhlasí."));
        }
        lock(&self.throttle)?.succeeded(&source);
        let hash = self.new_hash(new).await?;
        self.store.lock()?.atomically(|store| {
            check_session(store, session, now)?;
            if *unlink_google && store.remove_google(session.account.id)? {
                tracing::info!(
                    user = session.account.id,
                    "Google was taken away by the person"
                );
            }
            store.set_password(session.account.id, &hash, Some(&session.digest))?;
            know_again(store, session, now)
        })
    }

    // ── for administrators ─────────────────────────────────────────────────

    /// Another administrator needs a proof of who makes one.
    pub async fn add_account(
        &self,
        admin: &Session,
        name: &str,
        role: Role,
        password: &str,
        proof: Option<&Proof>,
        now: i64,
    ) -> Result<Account, AppError> {
        self.check_passwords()?;
        let name = checked_name(name)?;
        let hash = self.new_hash(password).await?;
        let add = |store: &Store| store.add_account(&name, role, &hash, now);
        match (role, proof) {
            (Role::User, _) => add(&*self.store.lock()?),
            (Role::Admin, None) => Err(AppError::ProofNeeded),
            (Role::Admin, Some(proof)) => self.proved(admin, proof, now, add).await,
        }
    }

    /// Changes the role and blocking. Whoever makes somebody an administrator,
    /// or lets a blocked one in again, has to prove who they are.
    pub async fn change_account(
        &self,
        admin: &Session,
        id: i64,
        change: AccountChange,
        proof: Option<&Proof>,
        now: i64,
    ) -> Result<Account, AppError> {
        let rules = |account: &Account| account.role == Role::Admin && !account.blocked;
        let work = |store: &Store| {
            let before = store.account(id)?;
            let after = self.keeping_an_admin(store, |store| {
                store.change_account(id, change.revision, change.role, change.blocked)
            })?;
            Ok((!rules(&before) && rules(&after), after))
        };
        if let Some(proof) = proof {
            let (_, account) = self.proved(admin, proof, now, work).await?;
            return Ok(account);
        }
        self.store.lock()?.atomically(|store| match work(store)? {
            (true, _) => Err(AppError::ProofNeeded),
            (false, account) => Ok(account),
        })
    }

    /// Sets a password of somebody else's account, logs it out, turns its
    /// second step off, as whoever lost everything has to get in again, and
    /// takes its Google away, as somebody who knew the old password may have
    /// added that. The own
    /// one needs the old password, see `change_password`: whoever finds the
    /// page open must not take the account over.
    pub async fn reset_password(
        &self,
        admin: &Session,
        id: i64,
        password: &str,
        proof: Option<&Proof>,
        now: i64,
    ) -> Result<(), AppError> {
        self.check_passwords()?;
        if id == admin.account.id {
            return Err(AppError::invalid(
                "Svoje heslo změň v Nastavení, je k tomu potřeba to současné.",
            ));
        }
        let proof = proof.ok_or(AppError::ProofNeeded)?;
        let hash = self.new_hash(password).await?;
        self.proved(admin, proof, now, |store| reset_login(store, id, &hash))
            .await
    }

    async fn new_hash(&self, password: &str) -> Result<String, AppError> {
        password::check_new(password)?;
        self.hasher.hash(password).await
    }

    fn attempt(&self, source: &Source, now: i64) -> Result<(), AppError> {
        lock(&self.throttle)?
            .attempt(source, now)
            .map_err(AppError::Wait)
    }
}

/// Logs in to an account whose owner has just proved it. To be run atomically
/// with the proof.
fn open_session(store: &Store, credentials: &Credentials, now: i64) -> Result<Login, AppError> {
    let login = Login {
        session: random_hex::<32>()?,
        device: random_hex::<32>()?,
    };
    let expires = now + SESSION_SECONDS;
    store.add_session(credentials, &digest(&login.session), expires)?;
    store.add_device(credentials.account.id, &digest(&login.device), expires)?;
    Ok(login)
}

/// An error when the session ended since the request came: an administrator may
/// have reset the password or blocked the account in the meantime. For what
/// takes long before it writes anything.
pub fn check_session(store: &Store, session: &Session, now: i64) -> Result<(), AppError> {
    match store.session(&session.digest, now)? {
        Some(_) => Ok(()),
        None => Err(AppError::LoggedOut),
    }
}

/// The device of a session that goes on gets a new token to be known by, as all
/// devices were forgotten. To be run atomically.
fn know_again(store: &Store, session: &Session, now: i64) -> Result<String, AppError> {
    let device = random_hex::<32>()?;
    let expires = now + SESSION_SECONDS;
    store.add_device(session.account.id, &digest(&device), expires)?;
    Ok(device)
}

/// Only this password opens the account from now on. To be run atomically.
pub fn reset_login(store: &Store, user: i64, hash: &str) -> Result<(), AppError> {
    store.set_password(user, hash, None)?;
    store.remove_google(user)?;
    store.remove_second_step(user)
}

/// Computes one hash at a time, away from the only thread of the server.
struct Hasher {
    turn: Arc<Semaphore>,
    places: Semaphore,
}

impl Hasher {
    fn new() -> Self {
        Self {
            turn: Arc::new(Semaphore::new(1)),
            places: Semaphore::new(MAX_WAITING),
        }
    }

    async fn hash(&self, password: &str) -> Result<String, AppError> {
        let password = password.to_owned();
        self.compute(move || password::hash(&password)).await?
    }

    async fn matches(&self, password: &str, hash: String) -> Result<bool, AppError> {
        let password = password.to_owned();
        self.compute(move || password::matches(&password, &hash))
            .await
    }

    async fn compute<T: Send + 'static>(
        &self,
        work: impl FnOnce() -> T + Send + 'static,
    ) -> Result<T, AppError> {
        let _place = self.places.try_acquire().map_err(|_| AppError::Wait(5))?;
        let turn = self.turn.clone().acquire_owned().await;
        let turn = turn.map_err(AppError::internal)?;
        // The work goes on when the client leaves, so it keeps its turn.
        tokio::task::spawn_blocking(move || {
            let result = work();
            drop(turn);
            result
        })
        .await
        .map_err(AppError::internal)
    }
}

fn checked_name(name: &str) -> Result<String, AppError> {
    let name = tidy(name);
    if name.is_empty() || !fits(&name, MAX_NAME_CHARS) {
        return Err(AppError::invalid(format!(
            "Jméno musí mít 1 až {MAX_NAME_CHARS} znaků."
        )));
    }
    Ok(name)
}

fn lock<T>(mutex: &Mutex<T>) -> Result<MutexGuard<'_, T>, AppError> {
    mutex
        .lock()
        .map_err(|_| AppError::internal("login state is poisoned"))
}

/// What the database keeps instead of a token.
fn digest(token: &str) -> String {
    hex::encode(Sha256::digest(token))
}

pub fn random_hex<const BYTES: usize>() -> Result<String, AppError> {
    let mut random = [0; BYTES];
    getrandom::fill(&mut random).map_err(AppError::internal)?;
    Ok(hex::encode(random))
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use tokio::time::timeout;

    use super::*;

    #[tokio::test]
    async fn work_of_a_client_that_left_still_blocks_the_next() {
        let hasher = Hasher::new();
        let (finish, finished) = std::sync::mpsc::channel::<()>();
        let left = hasher.compute(move || finished.recv().is_ok());
        assert!(timeout(Duration::from_millis(20), left).await.is_err());
        let next = hasher.compute(|| ());
        assert!(timeout(Duration::from_millis(20), next).await.is_err());
        finish.send(()).expect("still at work");
        assert!(hasher.compute(|| ()).await.is_ok());
    }
}
