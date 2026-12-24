//! Proving again who one is, for what a phone left open must not be enough:
//! the second step of logging in, new administrators and passwords of others.

use serde::Deserialize;

use super::{Auth, check_session, lock, second_step};
use crate::error::AppError;
use crate::store::{Session, Store};
use crate::throttle::Source;

/// What somebody logged in gives to prove it. No `Debug`: it must not end up in
/// a log.
#[derive(Deserialize)]
pub struct Proof {
    password: String,
    /// Of the second step, when that is on.
    code: Option<String>,
}

impl Auth {
    /// Does `work`, atomically, for the person of the session who has just
    /// proved who they are. When it fails, no code is used up.
    pub async fn proved<T>(
        &self,
        session: &Session,
        proof: &Proof,
        now: i64,
        work: impl FnOnce(&Store) -> Result<T, AppError>,
    ) -> Result<T, AppError> {
        let user = session.account.id;
        let source = Source::Proof(user);
        self.attempt(&source, now)
            .inspect_err(|_| self.refusals.note(now))?;
        let stored = self
            .store
            .lock()?
            .credentials(&session.account.name)?
            .ok_or(AppError::LoggedOut)?;
        if !self
            .hasher
            .matches(&proof.password, stored.password)
            .await?
        {
            self.refusals.note(now);
            return Err(AppError::invalid("Tvoje heslo nesouhlasí."));
        }
        let mut is_proved = false;
        let done = self.store.lock()?.atomically(|store| {
            check_session(store, session, now)?;
            second_step::pass(store, user, proof.code.as_deref(), now)
                .inspect_err(|error| self.note_wrong_code(error, now))?;
            is_proved = true;
            work(store)
        });
        // Not for the password alone: that must not bring new guesses of codes.
        if is_proved {
            lock(&self.throttle)?.succeeded(&source);
        }
        done
    }
}
