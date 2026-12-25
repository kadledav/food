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
use crate::models::Setting;
use crate::password;
use crate::refusals::Refusals;
use crate::store::{
    Account, Credentials, KeyHolder, Role, Session, SharedStore, ShortcutKey, Store, name_key,
};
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
    refusals: Refusals,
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
    /// Of the second step, when that is on and Google is to go.
    code: Option<String>,
}

/// What a browser gets after logging in.
pub struct Login {
    pub session: String,
    pub device: String,
}

/// A key for shortcuts right after it was made. No `Debug`, and nothing keeps
/// the secret.
pub struct NewShortcutKey {
    pub key: ShortcutKey,
    pub secret: String,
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
            refusals: Refusals::default(),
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
        let name = checked_name("Jméno", name)?;
        let hash = self.new_hash(password, &name).await?;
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
            self.refusals.note(now);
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
        let wrong = || {
            self.refusals.note(now);
            AppError::invalid("Jméno nebo heslo nesouhlasí.")
        };
        let name = tidy(name);
        if !fits(&name, MAX_NAME_CHARS) {
            return Err(wrong());
        }
        let source = self.source(&name, device, now)?;
        self.attempt(&source, now)
            .inspect_err(|_| self.refusals.note(now))?;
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
        let login = self
            .start_session(&credentials, code, now)
            .inspect_err(|error| self.note_wrong_code(credentials.account.id, error, now))?;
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

    /// Logs the account out everywhere else, with `keys` also ends its keys for
    /// shortcuts. Returns the token by which this device stays known.
    pub fn log_out_others(
        &self,
        session: &Session,
        keys: bool,
        now: i64,
    ) -> Result<String, AppError> {
        let (user, keep) = (session.account.id, Some(session.digest.as_str()));
        self.store.lock()?.atomically(|store| {
            check_session(store, session, now)?;
            if keys {
                store.shut_out(user, keep)?;
            } else {
                store.log_out(user, keep)?;
            }
            know_again(store, session, now)
        })
    }

    /// Changes the own password; other devices are logged out. Taking Google
    /// away with it needs the same proof as doing only that. Returns the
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
            code,
        } = change;
        self.check_passwords()?;
        password::check_new(new, &session.account.name)?;
        let source = Source::User(session.account.id);
        self.attempt(&source, now)
            .inspect_err(|_| self.refusals.note(now))?;
        let stored = self
            .store
            .lock()?
            .credentials(&session.account.name)?
            .ok_or(AppError::LoggedOut)?;
        if !self.hasher.matches(old, stored.password).await? {
            self.refusals.note(now);
            return Err(AppError::invalid("Současné heslo nesouhlasí."));
        }
        let hash = self.new_hash(new, &session.account.name).await?;
        let mut is_proved = false;
        let done = self.store.lock()?.atomically(|store| {
            check_session(store, session, now)?;
            if *unlink_google {
                second_step::pass(store, session.account.id, code.as_deref(), now)
                    .inspect_err(|error| self.note_wrong_code(session.account.id, error, now))?;
            }
            is_proved = true;
            if *unlink_google && store.remove_google(session.account.id)? {
                tracing::info!(
                    user = session.account.id,
                    "Google was taken away by the person"
                );
            }
            store.set_password(session.account.id, &hash, Some(&session.digest))?;
            know_again(store, session, now)
        });
        // Not for the password alone: that must not bring new guesses of codes.
        if is_proved {
            lock(&self.throttle)?.succeeded(&source);
        }
        done
    }

    // ── keys for shortcuts ─────────────────────────────────────────────────

    pub fn add_shortcut_key(
        &self,
        session: &Session,
        name: &str,
        now: i64,
    ) -> Result<NewShortcutKey, AppError> {
        let name = checked_name("Název", name)?;
        let secret = random_hex::<32>()?;
        let key = self.store.lock()?.atomically(|store| {
            // The key must not outlive a change of the password that came
            // while this request was on its way.
            if store.session(&session.digest, now)?.is_none() {
                return Err(AppError::LoggedOut);
            }
            store.add_shortcut_key(session.account.id, &name, &digest(&secret), now)
        })?;
        Ok(NewShortcutKey { key, secret })
    }

    /// Whom a key belongs to. A right one always gets through; wrong ones are
    /// slowed down all together.
    pub fn key_holder(&self, secret: Option<&str>, now: i64) -> Result<KeyHolder, AppError> {
        let secret = secret.ok_or(AppError::WrongKey)?;
        let holder = self.store.lock()?.use_shortcut_key(&digest(secret), now)?;
        if let Some(holder) = holder {
            return Ok(holder);
        }
        // The status of the answer does not say it.
        self.refusals.note(now);
        self.attempt(&Source::ShortcutKey, now)?;
        Err(AppError::WrongKey)
    }

    /// Fails when the key ended since the request began.
    pub fn check_holder(&self, holder: &KeyHolder) -> Result<(), AppError> {
        if self.store.lock()?.holds_shortcut_key(holder)? {
            Ok(())
        } else {
            Err(AppError::WrongKey)
        }
    }

    // ── for administrators ─────────────────────────────────────────────────

    /// Does `work`, atomically, for who still is an administrator. All that only
    /// an administrator may change goes through here, or with a proof through
    /// `proved_admin`: the role may have gone since the request came.
    fn as_admin<T>(
        &self,
        admin: &Session,
        now: i64,
        work: impl FnOnce(&Store) -> Result<T, AppError>,
    ) -> Result<T, AppError> {
        self.store.lock()?.atomically(|store| {
            check_admin(store, admin, now)?;
            work(store)
        })
    }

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
        let name = checked_name("Jméno", name)?;
        let hash = self.new_hash(password, &name).await?;
        let add = |store: &Store| store.add_account(&name, role, &hash, now);
        let account = match (role, proof) {
            (Role::User, _) => self.as_admin(admin, now, add)?,
            (Role::Admin, None) => return Err(AppError::ProofNeeded),
            (Role::Admin, Some(proof)) => self.proved_admin(admin, proof, now, add).await?,
        };
        log_new(admin, &account);
        Ok(account)
    }

    /// Changes the role and blocking. Whoever makes an administrator, or takes
    /// that away, blocks one or lets one in again, has to prove who they are,
    /// also for themselves: a phone left open must not shut anybody out.
    pub async fn change_account(
        &self,
        admin: &Session,
        id: i64,
        change: AccountChange,
        proof: Option<&Proof>,
        now: i64,
    ) -> Result<Account, AppError> {
        let work = |store: &Store| {
            let before = store.account(id)?;
            let after = self.keeping_an_admin(store, |store| {
                store.change_account(id, change.revision, change.role, change.blocked)
            })?;
            Ok((before, after))
        };
        let (before, after) = match proof {
            Some(proof) => self.proved_admin(admin, proof, now, work).await?,
            None => self.as_admin(admin, now, |store| {
                let (before, after) = work(store)?;
                let is_blocking = before.blocked != after.blocked;
                if before.role != after.role || after.role == Role::Admin && is_blocking {
                    return Err(AppError::ProofNeeded);
                }
                Ok((before, after))
            })?,
        };
        log_change(admin, &before, &after);
        Ok(after)
    }

    /// Sets how many requests to the model an account may start in a day; `None`
    /// is the default. No proof is needed: it lets nobody in, takes nothing
    /// away for good, and the highest limit is no great harm to who pays.
    pub fn limit_analyses(
        &self,
        admin: &Session,
        id: i64,
        revision: i64,
        limit: Option<u32>,
        now: i64,
    ) -> Result<Account, AppError> {
        let after = self.as_admin(admin, now, |store| {
            store.set_daily_analyses(id, revision, limit)
        })?;
        let (account, by) = (&after.name, &admin.account.name);
        tracing::info!(account, by, limit, "the daily limit of estimates was set");
        Ok(after)
    }

    /// Chooses which models work for an account. No proof, as with the limit,
    /// which bounds what the dearest of them can cost.
    pub fn choose_models(
        &self,
        admin: &Session,
        id: i64,
        revision: i64,
        setting: &Setting,
        now: i64,
    ) -> Result<Account, AppError> {
        let after = self.as_admin(admin, now, |store| store.set_models(id, revision, setting))?;
        let (account, by) = (&after.name, &admin.account.name);
        tracing::info!(account, by, preset = ?setting.preset(), "the models were chosen");
        Ok(after)
    }

    /// Sets a password of somebody else's account, logs it out, turns its
    /// second step off, as whoever lost everything has to get in again, and
    /// takes its Google away, as somebody who knew the old password may have
    /// added that. The own one needs the old password, see `change_password`:
    /// whoever finds the page open must not take the account over.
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
        let name = self.store.lock()?.account(id)?.name;
        let hash = self.new_hash(password, &name).await?;
        self.proved_admin(admin, proof, now, |store| reset_login(store, id, &hash))
            .await?;
        let by = &admin.account.name;
        tracing::info!(
            account = name,
            by,
            "a new password was set, the second step and Google are off"
        );
        Ok(())
    }

    async fn new_hash(&self, password: &str, name: &str) -> Result<String, AppError> {
        password::check_new(password, name)?;
        self.hasher.hash(password).await
    }

    /// A wrong code is a failed login too; one that is only missing is not.
    /// Somebody may have got through the rest, so that is said for each, at most
    /// as often as they may guess.
    fn note_wrong_code(&self, user: i64, error: &AppError, now: i64) {
        if !matches!(error, AppError::WrongCode { .. }) {
            return;
        }
        if self.only_google {
            tracing::warn!(user, "a proof by Google with a wrong code");
        } else {
            tracing::warn!(user, "a right password with a wrong code");
        }
        self.refusals.note(now);
    }

    fn attempt(&self, source: &Source, now: i64) -> Result<(), AppError> {
        lock(&self.throttle)?
            .attempt(source, now)
            .map_err(AppError::Wait)
    }
}

/// Who may in and who looks after them, for the log. Names only: it is read by
/// whoever looks after the server, and they know the names from the commands.
fn log_change(admin: &Session, before: &Account, after: &Account) {
    let (account, by) = (&after.name, &admin.account.name);
    match (before.role, after.role) {
        (Role::User, Role::Admin) => {
            tracing::info!(account, by, "the account may manage accounts now");
        }
        (Role::Admin, Role::User) => {
            tracing::info!(account, by, "the account may not manage accounts any more");
        }
        _ => {}
    }
    match (before.blocked, after.blocked) {
        (false, true) => tracing::info!(account, by, "the account was blocked"),
        (true, false) => tracing::info!(account, by, "the account was unblocked"),
        _ => {}
    }
}

fn log_new(admin: &Session, new: &Account) {
    let (account, by) = (&new.name, &admin.account.name);
    match new.role {
        Role::Admin => tracing::info!(account, by, "a new administrator was added"),
        Role::User => tracing::info!(account, by, "a new account was added"),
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

/// Fails when who asked is no administrator any more, for example because
/// another one took that away while the request was on its way. To be run
/// atomically with what they asked for.
fn check_admin(store: &Store, session: &Session, now: i64) -> Result<(), AppError> {
    match store.session(&session.digest, now)? {
        Some(Session { account, .. }) if account.role == Role::Admin => Ok(()),
        Some(_) => Err(AppError::Forbidden),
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

fn checked_name(what: &str, name: &str) -> Result<String, AppError> {
    let name = tidy(name);
    if name.is_empty() || !fits(&name, MAX_NAME_CHARS) {
        return Err(AppError::invalid(format!(
            "{what} musí mít 1 až {MAX_NAME_CHARS} znaků."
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

    /// Who asked was an administrator when the request came, and is none when
    /// it is to be done.
    #[tokio::test]
    async fn who_is_no_administrator_any_more_changes_no_account() {
        let file = format!("food-administrator-{}.sqlite", std::process::id());
        let path = std::env::temp_dir().join(file);
        let store = Store::open(&path).expect("a store");
        let first = store.add_first_admin("eva", "-", 0).expect("a user");
        let admin = store.add_account("jan", Role::Admin, "-", 0);
        let admin = admin.expect("a user").id;
        let credentials = store.credentials("jan").expect("read").expect("jan");
        store.add_session(&credentials, "jan", 100).expect("in");
        let session = store.session("jan", 0).expect("read").expect("a session");
        store
            .change_account(admin, session.account.revision, Role::User, false)
            .expect("no administrator");
        let revision = store.account(first).expect("eva").revision;
        let auth = Auth::new(SharedStore::new(store), false).expect("logins");

        let refused = async |now| {
            let change = AccountChange {
                revision,
                role: Role::Admin,
                blocked: false,
            };
            [
                auth.limit_analyses(&session, first, revision, Some(1), now),
                auth.choose_models(&session, first, revision, &Setting::Cheapest, now),
                auth.change_account(&session, first, change, None, now)
                    .await,
            ]
        };
        for refused in refused(0).await {
            assert!(matches!(refused, Err(AppError::Forbidden)), "{refused:?}");
        }
        // The session is over.
        for refused in refused(100).await {
            assert!(matches!(refused, Err(AppError::LoggedOut)), "{refused:?}");
        }
        let after = auth.store.lock().and_then(|store| store.account(first));
        assert_eq!(after.expect("eva").revision, revision);
        drop(auth);
        for end in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{end}", path.display()));
        }
    }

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
