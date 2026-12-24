//! One attempt to log in by Google, from the button to the way back. Anybody
//! may start one, so the server remembers none: the browser carries it in a
//! cookie sealed with a key that lives as long as this process. Everything
//! that leaves the browser or comes back is derived from the secret in it.

use std::collections::VecDeque;
use std::sync::{Mutex, PoisonError};

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use hmac::{Hmac, KeyInit, Mac};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

use crate::error::AppError;

/// Long enough to log in to Google on a new phone.
pub const SECONDS: i64 = 15 * 60;
/// Another window continues an attempt only when this much of it is left.
const SHARED_SECONDS: i64 = 5 * 60;
/// Attempts that may end in a minute, each asks Google once. Devices that
/// logged in before are not held up by those of strangers.
const A_MINUTE: usize = 60;
/// Most ended attempts that are remembered.
const MAX_USED: usize = 2000;

/// What the person wants. Only the server can write it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Purpose {
    LogIn,
    /// The first administrator of this name; the code from the log was right.
    SetUp {
        name: String,
    },
    /// Whoever holds this session has proved who they are and adds Google.
    Link {
        user: i64,
        session: String,
    },
    /// To prove, in this session, who it is.
    Prove {
        user: i64,
        session: String,
    },
}

/// No `Debug`: the secret must not end up in a log.
#[derive(Serialize, Deserialize)]
pub struct Attempt {
    secret: String,
    pub purpose: Purpose,
    /// The address that Google sends the browser back to.
    pub back: String,
    expires: i64,
}

impl Attempt {
    pub fn new(purpose: Purpose, back: String, now: i64) -> Result<Self, AppError> {
        Ok(Self {
            secret: hex::encode(random()?),
            purpose,
            back,
            expires: now + SECONDS,
        })
    }

    /// Goes through the address of the browser, so nothing else follows from it.
    pub fn state(&self) -> String {
        self.derived("state")
    }

    pub fn nonce(&self) -> String {
        self.derived("nonce")
    }

    /// Of PKCE: 64 characters, which RFC 7636 allows.
    pub fn verifier(&self) -> String {
        self.derived("verifier")
    }

    pub fn challenge(&self) -> String {
        URL_SAFE_NO_PAD.encode(Sha256::digest(self.verifier()))
    }

    fn derived(&self, what: &str) -> String {
        hex::encode(Sha256::digest(format!("{what} {}", self.secret)))
    }
}

pub struct Attempts {
    key: [u8; 32],
    /// The states of those that ended, and when, the oldest first.
    used: Mutex<VecDeque<(String, i64)>>,
}

impl Attempts {
    pub fn new() -> Result<Self, AppError> {
        Ok(Self {
            key: random()?,
            used: Mutex::default(),
        })
    }

    /// For the cookie.
    pub fn sealed(&self, attempt: &Attempt) -> Result<String, AppError> {
        let content = serde_json::to_vec(attempt).map_err(AppError::internal)?;
        let content = URL_SAFE_NO_PAD.encode(content);
        let seal = hex::encode(self.mac(&content)?.finalize().into_bytes());
        Ok(format!("{content}.{seal}"))
    }

    /// The attempt of a cookie, when it is ours, not over and not used.
    pub fn opened(&self, sealed: &str, now: i64) -> Option<Attempt> {
        let (content, seal) = sealed.split_once('.')?;
        let seal = hex::decode(seal).ok()?;
        self.mac(content).ok()?.verify_slice(&seal).ok()?;
        let content = URL_SAFE_NO_PAD.decode(content).ok()?;
        let attempt: Attempt = serde_json::from_slice(&content).ok()?;
        let is_over = attempt.expires <= now || self.is_used(&attempt.state());
        (!is_over).then_some(attempt)
    }

    /// A login that has begun in another window of the same browser, so that
    /// either of them may end it.
    pub fn shared(&self, sealed: &str, back: &str, now: i64) -> Option<Attempt> {
        self.opened(sealed, now).filter(|attempt| {
            attempt.purpose == Purpose::LogIn
                && attempt.back == back
                && attempt.expires - now >= SHARED_SECONDS
        })
    }

    /// Ends the attempt that the browser came back with. `is_known`: from a
    /// device that logged in before.
    pub fn use_up(
        &self,
        sealed: Option<&str>,
        state: &str,
        is_known: bool,
        now: i64,
    ) -> Result<Attempt, AppError> {
        let attempt = sealed.and_then(|sealed| self.opened(sealed, now));
        let attempt = attempt.ok_or(AppError::LostAttempt)?;
        let own = attempt.state();
        if !bool::from(own.as_bytes().ct_eq(state.as_bytes())) {
            return Err(AppError::LostAttempt);
        }
        let mut used = self.used.lock().unwrap_or_else(PoisonError::into_inner);
        used.retain(|(_, at)| (0..SECONDS).contains(&(now - at)));
        let lately = used.iter().filter(|(_, at)| now - at < 60).count();
        if !is_known && lately >= A_MINUTE {
            return Err(AppError::Wait(60));
        }
        if used.len() >= MAX_USED {
            used.pop_front();
        }
        used.push_back((own, now));
        Ok(attempt)
    }

    fn is_used(&self, state: &str) -> bool {
        let used = self.used.lock().unwrap_or_else(PoisonError::into_inner);
        used.iter().any(|(one, _)| one == state)
    }

    fn mac(&self, content: &str) -> Result<Hmac<Sha256>, AppError> {
        let mut mac = Hmac::<Sha256>::new_from_slice(&self.key).map_err(AppError::internal)?;
        mac.update(content.as_bytes());
        Ok(mac)
    }
}

fn random() -> Result<[u8; 32], AppError> {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes).map_err(AppError::internal)?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_800_000_000;
    const BACK: &str = "https://food.example.com/google";

    fn started(attempts: &Attempts, purpose: Purpose) -> (Attempt, String) {
        let attempt = Attempt::new(purpose, BACK.to_owned(), NOW).expect("an attempt");
        let sealed = attempts.sealed(&attempt).expect("a cookie");
        (attempt, sealed)
    }

    #[test]
    fn only_the_own_seal_opens_and_only_for_a_while() {
        let attempts = Attempts::new().expect("a key");
        let (attempt, sealed) = started(&attempts, Purpose::LogIn);
        let opened = attempts.opened(&sealed, NOW).expect("ours");
        assert_eq!(opened.state(), attempt.state());
        assert!(attempts.opened(&sealed, NOW + SECONDS).is_none());
        // The key of another process, a changed purpose, nonsense.
        let other = Attempts::new().expect("a key");
        assert!(other.opened(&sealed, NOW).is_none());
        let (content, seal) = sealed.split_once('.').expect("two parts");
        let content = URL_SAFE_NO_PAD.decode(content).expect("base64");
        let content = String::from_utf8(content).expect("JSON");
        let forged = content.replace("\"log_in\"", r#"{"prove":{"user":1,"session":"x"}}"#);
        assert_ne!(forged, content);
        let forged = format!("{}.{seal}", URL_SAFE_NO_PAD.encode(forged));
        for wrong in [forged.as_str(), "", ".", "x.y", content.as_str()] {
            assert!(attempts.opened(wrong, NOW).is_none(), "{wrong}");
        }
    }

    #[test]
    fn it_ends_once_and_only_with_its_state() {
        let attempts = Attempts::new().expect("a key");
        let (attempt, sealed) = started(&attempts, Purpose::LogIn);
        let (other, _) = started(&attempts, Purpose::LogIn);
        for (cookie, state) in [
            (None, attempt.state()),
            (Some(sealed.as_str()), other.state()),
            (Some(sealed.as_str()), attempt.nonce()),
            (Some(sealed.as_str()), String::new()),
        ] {
            assert!(attempts.use_up(cookie, &state, false, NOW).is_err());
        }
        // The wrong ones have not ended it.
        let state = attempt.state();
        assert!(attempts.use_up(Some(&sealed), &state, false, NOW).is_ok());
        assert!(attempts.use_up(Some(&sealed), &state, true, NOW).is_err());
    }

    #[test]
    fn windows_share_only_a_login_that_has_time_left() {
        let attempts = Attempts::new().expect("a key");
        let (attempt, sealed) = started(&attempts, Purpose::LogIn);
        let late = NOW + SECONDS - SHARED_SECONDS;
        let shared = attempts.shared(&sealed, BACK, late).expect("shared");
        assert_eq!(shared.state(), attempt.state());
        assert!(attempts.shared(&sealed, BACK, late + 1).is_none());
        let elsewhere = "https://other.example.com/google";
        assert!(attempts.shared(&sealed, elsewhere, NOW).is_none());
        let link = Purpose::Link {
            user: 1,
            session: "x".to_owned(),
        };
        let (_, link) = started(&attempts, link);
        assert!(attempts.shared(&link, BACK, NOW).is_none());
    }

    #[test]
    fn strangers_are_slowed_down_and_forgotten() {
        let attempts = Attempts::new().expect("a key");
        let end = |is_known, now| {
            let attempt = Attempt::new(Purpose::LogIn, BACK.to_owned(), now).expect("one");
            let sealed = attempts.sealed(&attempt).expect("a cookie");
            attempts.use_up(Some(&sealed), &attempt.state(), is_known, now)
        };
        let ended = (0..100).filter(|_| end(false, NOW).is_ok()).count();
        assert_eq!(ended, A_MINUTE);
        assert!(end(true, NOW).is_ok());
        assert!(end(false, NOW + 60).is_ok());
        for _ in 0..3000 {
            let _ = end(true, NOW + 60);
        }
        assert_eq!(attempts.used.lock().expect("the list").len(), MAX_USED);
        assert!(end(false, NOW + 60 + SECONDS).is_ok());
        assert_eq!(attempts.used.lock().expect("the list").len(), 1);
    }

    #[test]
    fn nothing_that_leaves_the_browser_tells_the_rest() {
        let (attempt, _) = started(&Attempts::new().expect("a key"), Purpose::LogIn);
        let (verifier, challenge) = (attempt.verifier(), attempt.challenge());
        let all = [attempt.state(), attempt.nonce(), verifier, challenge];
        for (n, one) in all.iter().enumerate() {
            assert!((43..=128).contains(&one.len()));
            assert!(!one.contains(&attempt.secret));
            assert!(all[n + 1..].iter().all(|other| other != one));
        }
    }
}
