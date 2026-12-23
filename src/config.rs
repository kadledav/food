//! Configuration from the environment.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::Duration;

use jiff::tz::TimeZone;

// No `Debug`: the key must not end up in a log.
#[derive(Clone)]
pub struct Config {
    pub listen: SocketAddr,
    pub database: PathBuf,
    pub time_zone: TimeZone,
    /// Host name the app is served under. When set, requests for any other
    /// host are refused, which stops DNS rebinding from a foreign page.
    pub public_host: Option<String>,
    /// Without it everything works except estimates by the model.
    pub analysis: Option<Analysis>,
    /// Most estimates a user may start in a day.
    pub daily_analyses: u32,
}

/// How to reach the Claude API.
#[derive(Clone)]
pub struct Analysis {
    pub api_key: String,
    pub model: String,
    pub precise_model: String,
    /// Instead of the real API, for tests and development.
    pub base_url: Option<String>,
    /// For a whole call.
    pub timeout: Duration,
}

/// A full menu from the stronger model takes a while.
const TIMEOUT: Duration = Duration::from_secs(180);

fn var(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|value| !value.is_empty())
}

/// Also for commands that need nothing else.
pub fn database_from_env() -> PathBuf {
    var("FOOD_DB")
        .unwrap_or_else(|| "/data/food.sqlite".to_owned())
        .into()
}

impl Config {
    pub fn from_env() -> Result<Self, String> {
        let listen = var("FOOD_LISTEN").unwrap_or_else(|| "0.0.0.0:8080".to_owned());
        let zone = var("FOOD_TIMEZONE").unwrap_or_else(|| "Europe/Prague".to_owned());
        let limit = var("FOOD_DAILY_ANALYSES").unwrap_or_else(|| "30".to_owned());
        Ok(Self {
            listen: listen
                .parse()
                .map_err(|error| format!("FOOD_LISTEN={listen}: {error}"))?,
            database: database_from_env(),
            time_zone: TimeZone::get(&zone)
                .map_err(|error| format!("FOOD_TIMEZONE={zone}: {error}"))?,
            public_host: var("FOOD_PUBLIC_HOST").map(|host| host.to_lowercase()),
            analysis: Analysis::from_env()?,
            daily_analyses: limit
                .parse()
                .map_err(|error| format!("FOOD_DAILY_ANALYSES={limit}: {error}"))?,
        })
    }
}

impl Analysis {
    fn from_env() -> Result<Option<Self>, String> {
        let Some(api_key) = var("FOOD_ANTHROPIC_API_KEY") else {
            return Ok(None);
        };
        let base_url = var("FOOD_ANTHROPIC_BASE_URL");
        if base_url.as_deref().is_some_and(|url| !is_safe(url)) {
            return Err("FOOD_ANTHROPIC_BASE_URL must be https:// or http://127.0.0.1".to_owned());
        }
        Ok(Some(Self {
            api_key,
            model: var("FOOD_MODEL").unwrap_or_else(|| "claude-haiku-5-5".to_owned()),
            precise_model: var("FOOD_MODEL_PRECISE")
                .unwrap_or_else(|| "claude-sonnet-5-6".to_owned()),
            base_url,
            timeout: TIMEOUT,
        }))
    }
}

/// The key and the photos must not travel in the open.
fn is_safe(url: &str) -> bool {
    url.starts_with("https://")
        || url
            .strip_prefix("http://127.0.0.1")
            .is_some_and(|rest| rest.is_empty() || rest.starts_with([':', '/']))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_key_goes_only_over_tls_or_to_this_machine() {
        for good in [
            "https://api.example.com",
            "http://127.0.0.1:8189",
            "http://127.0.0.1/",
        ] {
            assert!(is_safe(good), "{good}");
        }
        for bad in [
            "http://api.example.com",
            "http://127.0.0.1.example.com",
            "127.0.0.1",
        ] {
            assert!(!is_safe(bad), "{bad}");
        }
    }
}
