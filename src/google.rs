//! Login by Google: OpenID Connect, the authorization code flow with PKCE.
//! This module talks to Google and says who came back; who may in is decided in
//! `auth`. No token is kept.
//!
//! The ID token comes straight from the token endpoint over TLS, in exchange
//! for the secret of the client, so its signature is not checked: nobody but
//! Google could have written it. See
//! <https://developers.google.com/identity/openid-connect/openid-connect>.

mod attempt;

use std::net::Ipv4Addr;
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use reqwest::header::CONTENT_TYPE;
use reqwest::redirect::Policy;
use reqwest::{Client, StatusCode, Url};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use subtle::ConstantTimeEq;

use crate::config;
use crate::error::AppError;
use crate::fetch;

use attempt::{Attempt, Attempts};
pub use attempt::{Purpose, SECONDS as ATTEMPT_SECONDS};

/// The page of the app that Google sends the browser back to.
pub const BACK: &str = "/google";

const AUTHORIZATION: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const TOKEN: &str = "https://oauth2.googleapis.com/token";
/// Google writes either of them.
const ISSUERS: [&str; 2] = ["https://accounts.google.com", "accounts.google.com"];
const CONNECT_TIMEOUT: Duration = Duration::from_secs(3);
/// An answer has about 2 kB.
const MAX_ANSWER_BYTES: usize = 64 * 1024;
const MAX_SUB_CHARS: usize = 255;

pub struct Google {
    client: Client,
    client_id: String,
    client_secret: String,
    authorization: String,
    token: String,
    attempts: Attempts,
    /// Only in tests and development: a stand-in on this machine.
    is_fake: bool,
}

/// Who came back. No `Debug`: it is about a person.
pub struct Identity {
    /// Of the Google account; it never changes and is never used again.
    pub sub: String,
    /// In lower case, only when Google has verified it.
    pub email: Option<String>,
    /// When the person last logged in to Google, if Google says so.
    pub authenticated: Option<i64>,
}

/// What a browser needs to go to Google.
pub struct Departure {
    pub cookie: String,
    pub address: String,
}

/// How a browser came back.
pub struct Arrival<'a> {
    pub cookie: Option<&'a str>,
    pub state: &'a str,
    pub code: &'a str,
    /// The device has logged in before.
    pub is_known: bool,
}

/// The address to come back to, `None` for a host that Google does not take.
pub fn back_to(host: &str) -> Option<String> {
    let name = host.split(':').next().unwrap_or_default();
    let is_address = name.parse::<Ipv4Addr>().is_ok();
    (!is_address).then(|| format!("https://{host}{BACK}"))
}

impl Google {
    pub fn new(settings: config::Google) -> Result<Self, AppError> {
        let is_fake = settings.base_url.is_some();
        let client = Client::builder()
            .user_agent(concat!("food/", env!("CARGO_PKG_VERSION")))
            // The settings let a stand-in only to this machine.
            .https_only(!is_fake)
            .redirect(Policy::none())
            .referer(false)
            .connect_timeout(CONNECT_TIMEOUT)
            .timeout(settings.timeout)
            .pool_max_idle_per_host(0)
            .build()
            .map_err(AppError::internal)?;
        let at = |real: &str, path: &str| match &settings.base_url {
            Some(base) => format!("{}{path}", base.trim_end_matches('/')),
            None => real.to_owned(),
        };
        Ok(Self {
            client,
            authorization: at(AUTHORIZATION, "/auth"),
            token: at(TOKEN, "/token"),
            client_id: settings.client_id,
            client_secret: settings.client_secret,
            attempts: Attempts::new()?,
            is_fake,
        })
    }

    /// Where Google may send a browser that asks `host`; `None` where a login by
    /// Google cannot work. Only a stand-in may come back without encryption.
    pub fn back(&self, host: &str, public_hosts: &[String]) -> Option<String> {
        if public_hosts.iter().any(|public| public == host) {
            back_to(host)
        } else if self.is_fake && public_hosts.is_empty() && host.starts_with("127.0.0.1:") {
            Some(format!("http://{host}{BACK}"))
        } else {
            None
        }
    }

    /// `cookie` is of an attempt that the browser may have already.
    pub fn depart(
        &self,
        purpose: Purpose,
        back: String,
        cookie: Option<&str>,
        now: i64,
    ) -> Result<Departure, AppError> {
        let begun = cookie
            .filter(|_| purpose == Purpose::LogIn)
            .and_then(|cookie| self.attempts.shared(cookie, &back, now));
        let attempt = match begun {
            Some(attempt) => attempt,
            None => Attempt::new(purpose, back, now)?,
        };
        Ok(Departure {
            cookie: self.attempts.sealed(&attempt)?,
            address: self.address(&attempt)?,
        })
    }

    fn address(&self, attempt: &Attempt) -> Result<String, AppError> {
        let (state, nonce, challenge) = (attempt.state(), attempt.nonce(), attempt.challenge());
        let mut query = vec![
            ("client_id", self.client_id.as_str()),
            ("redirect_uri", &attempt.back),
            ("response_type", "code"),
            ("scope", "openid email"),
            ("state", &state),
            ("nonce", &nonce),
            ("code_challenge", &challenge),
            ("code_challenge_method", "S256"),
            // Somebody else may be logged in to Google in the same browser.
            ("prompt", "select_account"),
            ("hl", "cs"),
        ];
        if matches!(attempt.purpose, Purpose::Prove { .. }) {
            // Google promises neither: it does not know "log in again", and the
            // time comes only with verified apps that have it turned on.
            query.push(("max_age", "0"));
            query.push(("claims", r#"{"id_token":{"auth_time":{"essential":true}}}"#));
        }
        let address = Url::parse_with_params(&self.authorization, query);
        Ok(address.map_err(AppError::internal)?.into())
    }

    /// Who it is and what they wanted. The attempt is over then, however it ends.
    pub async fn arrive(
        &self,
        arrival: Arrival<'_>,
        now: i64,
    ) -> Result<(Purpose, Identity), AppError> {
        let attempt = self
            .attempts
            .use_up(arrival.cookie, arrival.state, arrival.is_known, now)?;
        let token = self.exchange(&attempt, arrival.code).await?;
        let identity = identity(&token, &self.client_id, &attempt.nonce(), now);
        let identity = identity.map_err(|why| {
            tracing::error!("a token of Google was refused: {why}");
            again()
        })?;
        Ok((attempt.purpose, identity))
    }

    async fn exchange(&self, attempt: &Attempt, code: &str) -> Result<String, AppError> {
        let verifier = attempt.verifier();
        let form = [
            ("grant_type", "authorization_code"),
            ("code", code),
            ("client_id", self.client_id.as_str()),
            ("client_secret", self.client_secret.as_str()),
            ("redirect_uri", &attempt.back),
            ("code_verifier", &verifier),
        ];
        let form = Url::parse_with_params("https://form.invalid", form);
        let form = form.map_err(AppError::internal)?;
        let request = self
            .client
            .post(self.token.as_str())
            .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
            .body(form.query().unwrap_or_default().to_owned());
        let answer = request.send().await.map_err(|error| silent(&error))?;
        let status = answer.status();
        let body = fetch::body(answer, MAX_ANSWER_BYTES).await;
        let body = body.map_err(|error| silent(&error))?.unwrap_or_default();
        if status == StatusCode::OK {
            let answer: Option<Tokens> = serde_json::from_slice(&body).ok();
            return answer.map(|answer| answer.id_token).ok_or_else(|| {
                tracing::error!("Google sent an unreadable answer instead of a token");
                again()
            });
        }
        let problem: Problem = serde_json::from_slice(&body).unwrap_or_default();
        Err(match problem.error.as_str() {
            // Also a code that somebody made up.
            "invalid_grant" => {
                tracing::warn!("Google did not take the code of a login");
                again()
            }
            known @ ("invalid_client" | "unauthorized_client" | "redirect_uri_mismatch") => {
                tracing::error!(
                    "Google refuses this app ({known}): compare FOOD_GOOGLE_CLIENT_ID, \
                     FOOD_GOOGLE_CLIENT_SECRET and the redirect addresses with the client in \
                     the Google Cloud Console"
                );
                AppError::Unavailable(
                    "Přihlášení přes Google není na serveru správně nastavené. Podrobnosti jsou \
                     v logu."
                        .to_owned(),
                )
            }
            _ => {
                tracing::warn!(status = status.as_u16(), "Google refused a login");
                unavailable()
            }
        })
    }
}

fn again() -> AppError {
    AppError::invalid("Google přihlášení nepotvrdil. Zkus to znovu.")
}

fn unavailable() -> AppError {
    AppError::Unavailable("Google teď neodpovídá. Zkus to za chvíli znovu.".to_owned())
}

fn silent(error: &reqwest::Error) -> AppError {
    tracing::warn!(timeout = error.is_timeout(), "Google did not answer");
    unavailable()
}

#[derive(Deserialize)]
struct Tokens {
    id_token: String,
}

#[derive(Default, Deserialize)]
struct Problem {
    #[serde(default)]
    error: String,
}

#[derive(Deserialize)]
struct Claims {
    iss: String,
    aud: String,
    azp: Option<String>,
    exp: i64,
    nonce: Option<String>,
    sub: String,
    email: Option<String>,
    #[serde(default)]
    email_verified: bool,
    auth_time: Option<i64>,
}

/// The middle one of the three parts of a token.
fn claims<T: DeserializeOwned>(token: &str) -> Option<T> {
    let mut parts = token.split('.');
    let (_, content, _) = (parts.next()?, parts.next()?, parts.next()?);
    let content = URL_SAFE_NO_PAD.decode(content).ok()?;
    let is_whole = parts.next().is_none();
    serde_json::from_slice(&content).ok().filter(|_| is_whole)
}

/// Whom the token is about, or what is wrong with it.
fn identity(token: &str, client_id: &str, nonce: &str, now: i64) -> Result<Identity, &'static str> {
    let claims: Claims = claims(token).ok_or("it cannot be read")?;
    let is_for_us = claims.aud == client_id && claims.azp.is_none_or(|azp| azp == client_id);
    let answers = claims.nonce.unwrap_or_default();
    let answers = bool::from(answers.as_bytes().ct_eq(nonce.as_bytes()));
    let is_id = (1..=MAX_SUB_CHARS).contains(&claims.sub.len()) && claims.sub.is_ascii();
    for (is_good, wrong) in [
        (ISSUERS.contains(&claims.iss.as_str()), "another issuer"),
        (is_for_us, "it is for another app"),
        (claims.exp > now, "it is over, or the clock here is wrong"),
        (answers, "it does not answer this attempt"),
        (is_id, "it is about nobody"),
    ] {
        if !is_good {
            return Err(wrong);
        }
    }
    let email = claims.email.filter(|_| claims.email_verified);
    Ok(Identity {
        sub: claims.sub,
        email: email.map(|email| email.to_ascii_lowercase()),
        authenticated: claims.auth_time,
    })
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    const NOW: i64 = 1_800_000_000;
    const CLIENT: &str = "1-test.apps.googleusercontent.com";

    fn token(claims: &Value) -> String {
        format!("e30.{}.c2ln", URL_SAFE_NO_PAD.encode(claims.to_string()))
    }

    fn good() -> Value {
        json!({
            "iss": "https://accounts.google.com", "aud": CLIENT, "azp": CLIENT, "nonce": "n",
            "exp": NOW + 3600, "iat": NOW, "sub": "10769150350006150715113082367",
            "email": "Eva@Example.com", "email_verified": true,
        })
    }

    #[test]
    fn a_token_must_be_for_this_app_this_attempt_and_now() {
        let read = |claims: &Value| identity(&token(claims), CLIENT, "n", NOW);
        let Ok(eva) = read(&good()) else {
            panic!("a good one is refused");
        };
        assert_eq!(eva.email.as_deref(), Some("eva@example.com"));
        assert_eq!(eva.authenticated, None);
        for (name, value) in [
            ("iss", json!("https://accounts.google.com.example.com")),
            ("iss", json!("http://accounts.google.com")),
            ("aud", json!("2-other.apps.googleusercontent.com")),
            ("aud", json!([CLIENT, "2-other.apps.googleusercontent.com"])),
            ("aud", json!(null)),
            ("azp", json!("2-other.apps.googleusercontent.com")),
            ("exp", json!(NOW)),
            ("exp", json!(null)),
            ("nonce", json!("m")),
            ("nonce", json!(null)),
            ("sub", json!("")),
            ("sub", json!("x".repeat(256))),
            ("sub", json!(null)),
        ] {
            let mut claims = good();
            claims[name] = value;
            assert!(read(&claims).is_err(), "{claims}");
        }
        let whole = token(&good());
        for wrong in ["", "a.b", "a.b.c", &format!("{whole}.x"), &whole[..40]] {
            assert!(identity(wrong, CLIENT, "n", NOW).is_err(), "{wrong}");
        }
    }

    #[test]
    fn an_address_counts_only_when_it_is_verified() {
        for verified in [json!(false), json!(null), json!("true")] {
            let mut claims = good();
            claims["email_verified"] = verified;
            let read = identity(&token(&claims), CLIENT, "n", NOW).ok();
            assert_eq!(read.and_then(|one| one.email), None);
        }
    }

    #[test]
    fn it_comes_back_only_to_a_public_name_over_https() {
        let google = |base: Option<&str>| {
            let made = Google::new(config::Google {
                client_id: CLIENT.to_owned(),
                client_secret: "secret".to_owned(),
                base_url: base.map(str::to_owned),
                timeout: Duration::from_secs(1),
                only: false,
            });
            made.unwrap_or_else(|_| panic!("a client"))
        };
        let hosts = ["food.example.com:8444", "192.0.2.10"].map(str::to_owned);
        let real = google(None);
        assert_eq!(
            real.back("food.example.com:8444", &hosts).as_deref(),
            Some("https://food.example.com:8444/google")
        );
        for other in ["192.0.2.10", "food.example.com", "evil.example.com", ""] {
            assert_eq!(real.back(other, &hosts), None, "{other}");
        }
        assert_eq!(real.back("127.0.0.1:8080", &[]), None);
        let fake = google(Some("http://127.0.0.1:1"));
        assert_eq!(
            fake.back("127.0.0.1:8080", &[]).as_deref(),
            Some("http://127.0.0.1:8080/google")
        );
        assert_eq!(fake.back("evil.example.com", &[]), None);
    }
}
