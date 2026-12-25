//! Proving again who one is, for what a phone left open must not be enough:
//! the second step of logging in, new administrators and passwords of others.

use serde::Deserialize;

use super::{Auth, check_admin, check_session, lock, second_step};
use crate::error::AppError;
use crate::store::{Session, Store};
use crate::throttle::Source;

/// What somebody logged in gives to prove it. No `Debug`: it must not end up in
/// a log.
#[derive(Deserialize)]
pub struct Proof {
    /// Where only Google lets people in, they come back from there instead.
    password: Option<String>,
    /// Of the second step, when that is on.
    code: Option<String>,
}

impl Auth {
    /// Does `work`, atomically, for the person of the session who has just
    /// proved who they are. When it fails, no code is used up. Only for their
    /// own account: a proof says who somebody is, not what they may.
    pub async fn proved<T>(
        &self,
        session: &Session,
        proof: &Proof,
        now: i64,
        work: impl FnOnce(&Store) -> Result<T, AppError>,
    ) -> Result<T, AppError> {
        self.prove(check_session, session, proof, now, work).await
    }

    /// The same for what only an administrator may do, see `as_admin`.
    pub(super) async fn proved_admin<T>(
        &self,
        admin: &Session,
        proof: &Proof,
        now: i64,
        work: impl FnOnce(&Store) -> Result<T, AppError>,
    ) -> Result<T, AppError> {
        self.prove(check_admin, admin, proof, now, work).await
    }

    /// `check` tells whether they still may, in the same transaction as `work`.
    async fn prove<T>(
        &self,
        check: impl FnOnce(&Store, &Session, i64) -> Result<(), AppError>,
        session: &Session,
        proof: &Proof,
        now: i64,
        work: impl FnOnce(&Store) -> Result<T, AppError>,
    ) -> Result<T, AppError> {
        let user = session.account.id;
        let source = Source::Proof(user);
        let attempt = || {
            self.attempt(&source, now)
                .inspect_err(|_| self.refusals.note(now))
        };
        if self.is_only_google() {
            if self.proof_left(session, now) == 0 {
                return Err(AppError::ProofNeeded);
            }
            attempt()?;
        } else {
            let password = proof.password.as_deref().ok_or(AppError::ProofNeeded)?;
            attempt()?;
            self.check_password(session, password, now).await?;
        }
        let mut is_proved = false;
        let done = self.store.lock()?.atomically(|store| {
            check(store, session, now)?;
            second_step::pass(store, user, proof.code.as_deref(), now)
                .inspect_err(|error| self.note_wrong_code(user, error, now))?;
            is_proved = true;
            work(store)
        });
        // Not for the password alone: that must not bring new guesses of codes.
        if is_proved {
            lock(&self.throttle)?.succeeded(&source);
        }
        done
    }

    async fn check_password(
        &self,
        session: &Session,
        password: &str,
        now: i64,
    ) -> Result<(), AppError> {
        let stored = self
            .store
            .lock()?
            .credentials(&session.account.name)?
            .ok_or(AppError::LoggedOut)?;
        if self.hasher.matches(password, stored.password).await? {
            Ok(())
        } else {
            self.refusals.note(now);
            Err(AppError::invalid("Tvoje heslo nesouhlasí."))
        }
    }
}
