//! Personal keys: for shortcuts of a phone, which write, and for programs that
//! read. Neither opens what the other is for, and none opens the pages.

use super::{Auth, Proof, check_session, checked_name, digest, random_hex};
use crate::error::AppError;
use crate::store::{KeyHolder, KeyKind, NewPersonalKey, PersonalKey, Session, Store};
use crate::throttle::Source;

const DAY: i64 = 24 * 3600;
/// How long a key for reading holds when nobody says, and at most.
const USUAL_DAYS: u32 = 30;
const MOST_DAYS: u32 = 90;

/// What any key is asked for with.
#[derive(Clone, Copy)]
pub struct WantedKey<'a> {
    pub name: &'a str,
    /// By which request, for the page to find it again.
    pub attempt: Option<&'a str>,
}

/// A key right after it was made. No `Debug`, and nothing keeps the secret.
pub struct NewKey {
    pub key: PersonalKey,
    pub secret: String,
}

impl NewKey {
    /// To be run atomically with the check of who asks for it.
    fn make(
        store: &Store,
        kind: KeyKind,
        user: i64,
        wanted: WantedKey<'_>,
        ends: Option<i64>,
        now: i64,
    ) -> Result<Self, AppError> {
        let secret = random_hex::<32>()?;
        let new = NewPersonalKey {
            name: wanted.name,
            digest: &digest(&secret),
            ends,
            attempt: wanted.attempt,
        };
        let key = store.add_personal_key(kind, user, &new, now)?;
        Ok(Self { key, secret })
    }
}

impl Auth {
    /// No proof is needed: it reads one sentence.
    pub fn add_shortcut_key(
        &self,
        session: &Session,
        wanted: WantedKey<'_>,
        now: i64,
    ) -> Result<NewKey, AppError> {
        let name = &checked_name("Název", wanted.name)?;
        let wanted = WantedKey { name, ..wanted };
        self.store.lock()?.atomically(|store| {
            // The key must not outlive a change of the password that came
            // while this request was on its way.
            check_session(store, session, now)?;
            NewKey::make(
                store,
                KeyKind::Shortcut,
                session.account.id,
                wanted,
                None,
                now,
            )
        })
    }

    /// Whoever has it reads the whole diary, so a phone left open is not enough
    /// to make one, and it always ends.
    pub async fn add_reading_key(
        &self,
        session: &Session,
        wanted: WantedKey<'_>,
        days: Option<u32>,
        proof: Option<&Proof>,
        now: i64,
    ) -> Result<NewKey, AppError> {
        let name = &checked_name("Název", wanted.name)?;
        let wanted = WantedKey { name, ..wanted };
        let days = days.unwrap_or(USUAL_DAYS);
        if !(1..=MOST_DAYS).contains(&days) {
            return Err(AppError::invalid(format!(
                "Klíč může platit 1 až {MOST_DAYS} dní."
            )));
        }
        let proof = proof.ok_or(AppError::ProofNeeded)?;
        let (user, ends) = (session.account.id, now + i64::from(days) * DAY);
        let made = self
            .proved(session, proof, now, |store| {
                NewKey::make(store, KeyKind::Reading, user, wanted, Some(ends), now)
            })
            .await?;
        // Without its name, which is a text of the person.
        tracing::info!(user, days, "a key for reading was made");
        Ok(made)
    }

    /// Whom a key belongs to. A right one always gets through; wrong ones are
    /// slowed down all together.
    pub fn key_holder(
        &self,
        kind: KeyKind,
        secret: Option<&str>,
        now: i64,
    ) -> Result<KeyHolder, AppError> {
        let secret = secret.ok_or(AppError::WrongKey)?;
        let holder = self
            .store
            .lock()?
            .use_personal_key(kind, &digest(secret), now)?;
        if let Some(holder) = holder {
            return Ok(holder);
        }
        // The status of the answer to a shortcut does not say it.
        self.refusals.note(now);
        self.attempt(&Source::Key(kind), now)?;
        Err(AppError::WrongKey)
    }

    /// Fails when the key ended since the request began.
    pub fn check_holder(&self, holder: &KeyHolder, now: i64) -> Result<(), AppError> {
        if self.store.lock()?.holds_personal_key(holder, now)? {
            Ok(())
        } else {
            Err(AppError::WrongKey)
        }
    }
}
