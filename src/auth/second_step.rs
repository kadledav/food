//! The second step of logging in: a code of an authenticator app or, when that
//! is lost, one of the recovery codes. The rule is `pass`; whoever logs in goes
//! through it in the same transaction that makes the session. A login by Google
//! does not, but whatever needs a proof does.

use super::{Auth, Proof, check_session, digest, lock};
use crate::error::AppError;
use crate::store::{SecondStep, Session, Store};
use crate::throttle::Source;
use crate::totp::{Code, Secret, base32};

const RECOVERY_CODES: usize = 8;
/// So that nobody finds one from its digest.
const RECOVERY_BYTES: usize = 10;
/// So long a secret waits for its first code.
const START_SECONDS: i64 = 15 * 60;
/// Characters written together in a recovery code.
const GROUP: usize = 4;

/// How it stands with an account.
pub enum State {
    Off,
    /// The secret was given out, no code has proved it yet.
    Started,
    On {
        recovery_left: u32,
        /// Tells a page that new codes were made whose answer it did not get.
        recovery_set: u32,
        /// Has somebody said that they have them?
        recovery_seen: bool,
        /// In seconds.
        since: i64,
    },
}

/// New recovery codes, which nobody will ever see again.
pub struct RecoveryCodes {
    pub codes: Vec<String>,
    /// The number of this set, for `see_recovery_codes`.
    pub set: u32,
}

impl Auth {
    pub fn second_step(&self, session: &Session, now: i64) -> Result<State, AppError> {
        let known = present(&*self.store.lock()?, session.account.id, now)?;
        Ok(match known {
            None => State::Off,
            Some(step) if !step.active => State::Started,
            Some(step) => State::On {
                recovery_left: step.recovery_left,
                recovery_set: step.recovery_set,
                recovery_seen: step.recovery_seen,
                since: step.started,
            },
        })
    }

    /// Makes the secret to put into an authenticator app, as text. Logging in
    /// does not change until `confirm_second_step`.
    pub async fn start_second_step(
        &self,
        session: &Session,
        proof: &Proof,
        now: i64,
    ) -> Result<String, AppError> {
        // Before the proof, which would want a code.
        check_is_on(&*self.store.lock()?, session, false)?;
        let secret = Secret::random()?;
        self.proved(session, proof, now, |store| {
            check_is_on(store, session, false)?;
            store.start_second_step(session.account.id, &secret, now)
        })
        .await?;
        Ok(secret.text())
    }

    /// The first right code turns the second step on.
    pub fn confirm_second_step(
        &self,
        session: &Session,
        code: &str,
        now: i64,
    ) -> Result<RecoveryCodes, AppError> {
        let user = session.account.id;
        // Before the attempt is counted: with nothing to guess, somebody at an
        // open phone would only slow down the owner.
        check_is_begun(&*self.store.lock()?, session, now)?;
        self.attempt(&Source::Proof(user), now)?;
        let codes = self.store.lock()?.atomically(|store| {
            check_session(store, session, now)?;
            check_is_begun(store, session, now)?;
            use_code(store, user, code, now)?;
            store.activate_second_step(user, now)?;
            new_recovery_codes(store, user)
        })?;
        lock(&self.throttle)?.succeeded(&Source::Proof(user));
        let account = &session.account.name;
        tracing::info!(account, "the second step was turned on");
        Ok(codes)
    }

    /// New recovery codes; the old ones end.
    pub async fn renew_recovery_codes(
        &self,
        session: &Session,
        proof: &Proof,
        now: i64,
    ) -> Result<RecoveryCodes, AppError> {
        let codes = self
            .proved(session, proof, now, |store| {
                check_is_on(store, session, true)?;
                new_recovery_codes(store, session.account.id)
            })
            .await?;
        let account = &session.account.name;
        tracing::info!(account, "new recovery codes were made");
        Ok(codes)
    }

    /// The person has the recovery codes of the set.
    pub fn see_recovery_codes(&self, session: &Session, set: u32) -> Result<(), AppError> {
        let is_seen = self
            .store
            .lock()?
            .see_recovery_codes(session.account.id, set)?;
        if is_seen {
            Ok(())
        } else {
            Err(AppError::conflict("Tyhle záložní kódy už neplatí."))
        }
    }

    pub async fn turn_off_second_step(
        &self,
        session: &Session,
        proof: &Proof,
        now: i64,
    ) -> Result<(), AppError> {
        self.proved(session, proof, now, |store| {
            check_is_on(store, session, true)?;
            store.remove_second_step(session.account.id)
        })
        .await?;
        let account = &session.account.name;
        tracing::info!(account, "the second step was turned off");
        Ok(())
    }
}

/// Lets through who proved the password of the account, or Google where that is
/// the only way: with the second step on only with a good code, which is used up
/// by that. To be run atomically with what it opens.
pub fn pass(store: &Store, user: i64, code: Option<&str>, now: i64) -> Result<(), AppError> {
    if !is_on(store, user)? {
        return Ok(());
    }
    let code = code.ok_or(AppError::CodeNeeded)?;
    use_code(store, user, code, now)
}

/// Uses up a code of the app or a recovery code.
fn use_code(store: &Store, user: i64, code: &str, now: i64) -> Result<(), AppError> {
    let step = store.second_step(user)?.ok_or(AppError::NotFound)?;
    let is_good = match Code::read(code) {
        Some(code) => match step.secret.step_of(&code, step.used, now)? {
            Some(step) => store.use_step(user, step)?,
            None => false,
        },
        None => store.use_recovery_code(user, &recovery_digest(code))?,
    };
    if is_good {
        Ok(())
    } else {
        Err(AppError::WrongCode { now })
    }
}

/// How it stands, without a secret that has waited too long. A clock that was
/// set back ends one too.
fn present(store: &Store, user: i64, now: i64) -> Result<Option<SecondStep>, AppError> {
    let step = store.second_step(user)?;
    Ok(step.filter(|step| step.active || (0..START_SECONDS).contains(&(now - step.started))))
}

fn is_on(store: &Store, user: i64) -> Result<bool, AppError> {
    Ok(store.second_step(user)?.is_some_and(|step| step.active))
}

fn check_is_on(store: &Store, session: &Session, expected: bool) -> Result<(), AppError> {
    if is_on(store, session.account.id)? == expected {
        return Ok(());
    }
    Err(AppError::conflict(if expected {
        "Druhý krok přihlášení je mezitím vypnutý."
    } else {
        "Druhý krok přihlášení už je zapnutý."
    }))
}

/// Does the secret wait for its first code?
fn check_is_begun(store: &Store, session: &Session, now: i64) -> Result<(), AppError> {
    check_is_on(store, session, false)?;
    if present(store, session.account.id, now)?.is_none() {
        return Err(AppError::conflict(
            "Zapnutí druhého kroku mezitím přestalo platit. Začni znovu.",
        ));
    }
    Ok(())
}

fn new_recovery_codes(store: &Store, user: i64) -> Result<RecoveryCodes, AppError> {
    let codes = (0..RECOVERY_CODES)
        .map(|_| {
            let mut random = [0; RECOVERY_BYTES];
            getrandom::fill(&mut random).map_err(AppError::internal)?;
            Ok(grouped(&base32(&random)))
        })
        .collect::<Result<Vec<_>, AppError>>()?;
    let digests: Vec<_> = codes.iter().map(|code| recovery_digest(code)).collect();
    let set = store.set_recovery_codes(user, &digests)?;
    Ok(RecoveryCodes { codes, set })
}

/// `ABCD-EFGH-IJKL-MNOP`
fn grouped(code: &str) -> String {
    let characters: Vec<_> = code.chars().collect();
    let groups = characters.chunks(GROUP).map(String::from_iter);
    groups.collect::<Vec<_>>().join("-")
}

/// Case, spaces and dashes do not matter, and digits that no code has stand for
/// the letters they look like.
fn recovery_digest(code: &str) -> String {
    let plain: String = code
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|character| match character.to_ascii_uppercase() {
            '0' => 'O',
            '1' => 'I',
            '8' => 'B',
            other => other,
        })
        .collect();
    digest(&plain)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_recovery_code_may_be_typed_loosely() {
        let code = grouped("ABCDOIBZ234567AA");
        assert_eq!(code, "ABCD-OIBZ-2345-67AA");
        for typed in [
            " abcd oibz 2345 67aa",
            "ABCDOIBZ234567AA",
            "abcd-018z-2345-67aa",
        ] {
            assert_eq!(recovery_digest(typed), recovery_digest(&code), "{typed}");
        }
        assert_ne!(
            recovery_digest("ABCD-OIBZ-2345-67AB"),
            recovery_digest(&code)
        );
    }
}
