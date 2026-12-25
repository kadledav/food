//! Which Google accounts may in, how they get to an account, and the mode in
//! which they are the only way. Talking to Google is done in `google`.
//!
//! An account of the app is opened by the id of the Google account that never
//! changes. An address written by an administrator only says who may be the
//! first; from then on it is a label.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

use super::{
    Auth, Login, Proof, check_session, checked_name, digest, know_again, lock, log_new,
    open_session,
};
use crate::error::AppError;
use crate::google::Identity;
use crate::password;
use crate::store::{Account, GoogleLink, Role, Session, Store};
use crate::throttle::Source;

/// For how long who came back from Google counts as proved in that session.
pub const PROOF_SECONDS: i64 = 5 * 60;
/// Longest address of an e-mail.
const MAX_EMAIL_BYTES: usize = 254;

/// Sessions whose person has just come back from Google, and until when.
#[derive(Default)]
pub struct Proved(Mutex<HashMap<String, i64>>);

impl Proved {
    fn add(&self, session: &Session, now: i64) {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        all.retain(|_, until| *until > now);
        all.insert(session.digest.clone(), now + PROOF_SECONDS);
    }

    /// Seconds that are left, 0 for nothing.
    pub fn left(&self, session: &Session, now: i64) -> i64 {
        let all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        all.get(&session.digest)
            .map_or(0, |until| (until - now).clamp(0, PROOF_SECONDS))
    }
}

/// Always the same, so nobody learns whom the app knows.
fn stranger() -> AppError {
    AppError::invalid(
        "Tenhle účet Googlu sem nemá přístup. Přihlas se jiným, nebo popros správce, ať ti ho \
         přidá.",
    )
}

impl Auth {
    pub fn is_only_google(&self) -> bool {
        self.only_google
    }

    /// For everything that works with passwords.
    pub(super) fn check_passwords(&self) -> Result<(), AppError> {
        if self.only_google {
            return Err(AppError::conflict(
                "Hesla se tu už nepoužívají, přihlašuje se přes Google. Načti aplikaci znovu.",
            ));
        }
        Ok(())
    }

    fn check_only_google(&self) -> Result<(), AppError> {
        if !self.only_google {
            return Err(AppError::conflict(
                "Tady se dál přihlašuje i heslem. Načti aplikaci znovu.",
            ));
        }
        Ok(())
    }

    /// Where passwords are not used any more, whoever got in by one is logged
    /// out: they may have known it from somebody. To be done at the start.
    pub fn end_password_sessions(&self) -> Result<(), AppError> {
        if self.only_google {
            let ended = self.store.lock()?.end_password_sessions()?;
            if ended > 0 {
                tracing::info!(ended, "logins by a password have ended");
            }
        }
        Ok(())
    }

    /// Nobody who administers the app has a way in that surely works.
    pub fn is_stuck(&self) -> Result<bool, AppError> {
        Ok(self.only_google
            && self.setup_code()?.is_none()
            && !self.store.lock()?.has_google_admin()?)
    }

    /// A return from Google that was refused is a failed login like a wrong
    /// password. A server that is out of order is not.
    pub fn note_refused_return(&self, error: &AppError, now: i64) {
        if matches!(
            error,
            AppError::Invalid(_) | AppError::LostAttempt | AppError::Wait(_)
        ) {
            self.refusals.note(now);
        }
    }

    /// Has anybody logged in on this device before?
    pub fn is_known_device(&self, device: Option<&str>, now: i64) -> Result<bool, AppError> {
        match device {
            Some(device) => self.store.lock()?.is_device(&digest(device), now),
            None => Ok(false),
        }
    }

    /// Checks what the first administrator writes before going to Google.
    pub fn begin_set_up_by_google(
        &self,
        code: &str,
        name: &str,
        now: i64,
    ) -> Result<String, AppError> {
        self.check_only_google()?;
        self.check_setup_code(code, now)?;
        lock(&self.throttle)?.succeeded(&Source::Setup);
        checked_name("Jméno", name)
    }

    /// Makes the first account, an administrator without a password.
    pub fn set_up_by_google(
        &self,
        name: &str,
        identity: &Identity,
        now: i64,
    ) -> Result<Login, AppError> {
        self.check_only_google()?;
        let email = verified(identity)?;
        let login = self.store.lock()?.atomically(|store| {
            let user = store.add_first_admin(name, &password::unmatchable(), now)?;
            store.set_google(user, Some(&identity.sub), email, now)?;
            open_account(store, user, now)
        })?;
        *lock(&self.setup_code)? = None;
        tracing::info!("the first administrator logged in by Google");
        Ok(login)
    }

    pub fn log_in_by_google(&self, identity: &Identity, now: i64) -> Result<Login, AppError> {
        self.store.lock()?.atomically(|store| {
            let known = store.user_of_google(&identity.sub)?;
            let user = match (known, &identity.email) {
                (Some(user), _) => Some(user),
                (None, Some(email)) => store.invited_by_google(email, now)?,
                (None, None) => None,
            };
            let Some(user) = user else {
                tracing::warn!("a login by a Google account that nobody here has");
                return Err(stranger());
            };
            if store.account(user)?.blocked {
                return Err(AppError::invalid("Tenhle účet je zablokovaný."));
            }
            if known.is_none() {
                store.set_google(user, Some(&identity.sub), verified(identity)?, now)?;
                tracing::info!(user, "an invitation was used: Google opens the account");
            }
            open_account(store, user, now)
        })
    }

    pub fn google_of(&self, session: &Session) -> Result<Option<GoogleLink>, AppError> {
        self.store.lock()?.google_of(session.account.id)
    }

    /// Lets who proved who they are go to Google for an account to add.
    pub async fn begin_link(
        &self,
        session: &Session,
        proof: &Proof,
        now: i64,
    ) -> Result<(), AppError> {
        self.check_passwords()?;
        self.proved(session, proof, now, |store| {
            check_is_free(store, session.account.id)
        })
        .await
    }

    /// Google opens the account of the session from now on.
    pub fn link(&self, session: &Session, identity: &Identity, now: i64) -> Result<(), AppError> {
        self.check_passwords()?;
        let user = session.account.id;
        self.store.lock()?.atomically(|store| {
            check_session(store, session, now)?;
            check_is_free(store, user)?;
            store.set_google(user, Some(&identity.sub), verified(identity)?, now)
        })?;
        tracing::info!(user, "Google was added by the person");
        Ok(())
    }

    /// Only the password opens the account again. Other devices are logged out
    /// and keys for shortcuts end: the Google account may be the reason. Returns
    /// the token by which this device stays known.
    pub async fn unlink(
        &self,
        session: &Session,
        proof: &Proof,
        now: i64,
    ) -> Result<String, AppError> {
        self.check_passwords()?;
        let user = session.account.id;
        let device = self
            .proved(session, proof, now, |store| {
                store.remove_google(user)?;
                store.shut_out(user, Some(&session.digest))?;
                know_again(store, session, now)
            })
            .await?;
        tracing::info!(user, "Google was taken away by the person");
        Ok(device)
    }

    /// Somebody logged in came back from Google to prove who they are.
    pub fn prove_by_google(
        &self,
        session: &Session,
        identity: &Identity,
        now: i64,
    ) -> Result<(), AppError> {
        self.check_only_google()?;
        let store = self.store.lock()?;
        check_session(&store, session, now)?;
        if !store.is_google_of(session.account.id, &identity.sub)? {
            return Err(AppError::invalid(
                "To je jiný účet Googlu, než kterým se přihlašuješ. Vyber ten svůj.",
            ));
        }
        // Google tells the time only to some apps; then it has to be a fresh one.
        if let Some(authenticated) = identity.authenticated
            && now - authenticated > PROOF_SECONDS
        {
            return Err(AppError::invalid(
                "Google se tě nezeptal na heslo. Odhlas se na google.com a potvrď to znovu.",
            ));
        }
        self.proved_by_google.add(session, now);
        Ok(())
    }

    /// Seconds for which the person of the session still counts as proved.
    pub fn proof_left(&self, session: &Session, now: i64) -> i64 {
        self.proved_by_google.left(session, now)
    }

    // ── for administrators ─────────────────────────────────────────────────

    /// An account that only Google opens.
    pub async fn invite_new(
        &self,
        admin: &Session,
        name: &str,
        role: Role,
        email: &str,
        proof: &Proof,
        now: i64,
    ) -> Result<Account, AppError> {
        self.check_only_google()?;
        let (name, email) = (checked_name("Jméno", name)?, checked_email(email)?);
        let account = self
            .proved_admin(admin, proof, now, |store| {
                let account = store.add_account(&name, role, &password::unmatchable(), now)?;
                store.set_google(account.id, None, &email, now)?;
                Ok(account)
            })
            .await?;
        log_new(admin, &account);
        Ok(account)
    }

    /// Writes an address to somebody else's account instead of whatever it has,
    /// or takes that away with `None`. Whoever has logged in with it is logged
    /// out, and the keys for shortcuts end. Where Google is the only way in, an
    /// address turns the second step off, as a new password does elsewhere:
    /// whoever lost everything has to get in again.
    pub async fn set_google(
        &self,
        admin: &Session,
        id: i64,
        email: Option<&str>,
        proof: &Proof,
        now: i64,
    ) -> Result<(), AppError> {
        if id == admin.account.id {
            return Err(AppError::invalid(if self.only_google {
                "Svůj vlastní Google tu změnit nejde, jen příkazem na serveru."
            } else {
                "Svůj Google si připoj v Nastavení."
            }));
        }
        let email = email.map(checked_email).transpose()?;
        let account = self
            .proved_admin(admin, proof, now, |store| {
                let account = store.account(id)?;
                // Also whoever has got in some other way: nothing else would end that.
                if self.only_google || email.is_none() {
                    store.shut_out(id, None)?;
                }
                if self.only_google && email.is_some() {
                    store.remove_second_step(id)?;
                }
                self.keeping_an_admin(store, |store| replace(store, id, email.as_deref(), now))?;
                Ok(account.name)
            })
            .await?;
        let by = &admin.account.name;
        match email {
            Some(_) if self.only_google => {
                tracing::info!(
                    account,
                    by,
                    "an address of Google was written, the second step is off"
                );
            }
            Some(_) => tracing::info!(account, by, "an address of Google was written"),
            None => tracing::info!(account, by, "Google was taken away"),
        }
        Ok(())
    }

    /// Does `work` unless the last administrator that Google lets in would be
    /// lost by it, when there is no other way.
    pub(super) fn keeping_an_admin<T>(
        &self,
        store: &Store,
        work: impl FnOnce(&Store) -> Result<T, AppError>,
    ) -> Result<T, AppError> {
        let had = self.only_google && store.has_google_admin()?;
        let done = work(store)?;
        if had && !store.has_google_admin()? {
            return Err(AppError::invalid(
                "Tohle je poslední správce, který se může přihlásit přes Google.",
            ));
        }
        Ok(done)
    }
}

fn open_account(store: &Store, user: i64, now: i64) -> Result<Login, AppError> {
    let name = store.account(user)?.name;
    let credentials = store.credentials(&name)?.ok_or(AppError::NotFound)?;
    let login = open_session(store, &credentials, now)?;
    store.mark_by_google(&digest(&login.session))?;
    Ok(login)
}

/// To be run atomically.
pub fn replace(store: &Store, user: i64, email: Option<&str>, now: i64) -> Result<(), AppError> {
    let was_used = store.google_of(user)?.is_some_and(|google| google.used);
    if was_used {
        store.shut_out(user, None)?;
    }
    match email {
        Some(email) => store.set_google(user, None, email, now),
        None => store.remove_google(user).map(drop),
    }
}

fn check_is_free(store: &Store, user: i64) -> Result<(), AppError> {
    if store.google_of(user)?.is_some_and(|google| google.used) {
        return Err(AppError::conflict("Google už k účtu připojený je."));
    }
    Ok(())
}

/// What ties an account to somebody new has to be verified.
fn verified(identity: &Identity) -> Result<&str, AppError> {
    identity.email.as_deref().ok_or_else(|| {
        AppError::invalid("Google u tohohle účtu nemá ověřený e-mail. Ověř ho tam a zkus to znovu.")
    })
}

/// As Google writes it, in lower case. Only plain characters: others may look
/// like them.
pub fn checked_email(email: &str) -> Result<String, AppError> {
    let email = email.trim();
    let is_good = email.len() <= MAX_EMAIL_BYTES
        && email.bytes().all(|byte| byte.is_ascii_graphic())
        && email.split_once('@').is_some_and(|(name, domain)| {
            let parts = domain.split('.');
            !name.is_empty()
                && !domain.contains('@')
                && domain.contains('.')
                && parts.clone().all(|part| !part.is_empty())
        });
    if is_good {
        Ok(email.to_ascii_lowercase())
    } else {
        Err(AppError::invalid(
            "Tohle není e-mail. Napiš ho přesně tak, jak je u účtu Googlu.",
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_proof_holds_five_minutes_in_its_session() {
        let session = |digest: &str| Session {
            account: Account {
                id: 1,
                revision: 1,
                name: "eva".to_owned(),
                role: Role::Admin,
                blocked: false,
                daily_analyses: None,
            },
            digest: digest.to_owned(),
            expires: i64::MAX,
        };
        let (proved, mine, other) = (Proved::default(), session("a"), session("b"));
        let now = 1_800_000_000;
        proved.add(&mine, now);
        assert_eq!(proved.left(&mine, now), 300);
        assert_eq!(proved.left(&mine, now + 299), 1);
        assert_eq!(proved.left(&mine, now + 300), 0);
        assert_eq!(proved.left(&mine, now + 9000), 0);
        assert_eq!(proved.left(&other, now), 0);
    }

    #[test]
    fn an_address_is_plain_and_in_lower_case() {
        assert_eq!(
            checked_email(" Eva.Nova+jidlo@Example.COM ").ok(),
            Some("eva.nova+jidlo@example.com".to_owned())
        );
        for wrong in [
            "",
            "eva",
            "@example.com",
            "eva@",
            "eva@example",
            "eva@example..com",
            "eva@example.com.",
            "eva@a@example.com",
            "eva nova@example.com",
            "eva@example.com,jan@example.com",
            // A letter K that is a sign of kelvins.
            "eva@\u{212a}ino.cz",
        ] {
            assert!(checked_email(wrong).is_err(), "{wrong}");
        }
    }
}
