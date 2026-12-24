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
    /// Host names the app is served under. When there are any, requests for
    /// other hosts are refused, which stops DNS rebinding from a foreign page.
    pub public_hosts: Vec<String>,
    /// Without it everything works except estimates by the model.
    pub analysis: Option<Analysis>,
    /// Most estimates a user may start in a day.
    pub daily_analyses: u32,
    /// Without it only what is known already is found by a barcode.
    pub products: Option<Products>,
    /// How long a shortcut waits for an estimate; less than a request may take.
    pub shortcut_wait: Duration,
    /// Without it people log in only by a password.
    pub google: Option<Google>,
}

/// The app as Google knows it, to log in by Google. No `Debug` either.
#[derive(Clone)]
pub struct Google {
    pub client_id: String,
    pub client_secret: String,
    /// Instead of Google, for tests and development, only on this machine.
    pub base_url: Option<String>,
    /// For one question. Somebody waits for it on the login screen.
    pub timeout: Duration,
    /// Nobody logs in by a password.
    pub only: bool,
}

/// How to reach Open Food Facts.
#[derive(Clone)]
pub struct Products {
    /// The real one, except for tests and development.
    pub base_url: String,
    /// They search by words elsewhere than they keep the products.
    pub search_url: String,
    /// For a whole question. Somebody stands in a shop and waits.
    pub timeout: Duration,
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
const PRODUCT_TIMEOUT: Duration = Duration::from_secs(7);
const SHORTCUT_WAIT: Duration = Duration::from_secs(20);
const GOOGLE_TIMEOUT: Duration = Duration::from_secs(8);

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
        let public_hosts = var("FOOD_PUBLIC_HOST")
            .map(|hosts| all_as_sent(&hosts))
            .transpose()?
            .unwrap_or_default();
        Ok(Self {
            listen: listen
                .parse()
                .map_err(|error| format!("FOOD_LISTEN={listen}: {error}"))?,
            database: database_from_env(),
            time_zone: TimeZone::get(&zone)
                .map_err(|error| format!("FOOD_TIMEZONE={zone}: {error}"))?,
            google: Google::read(var, &public_hosts)?,
            public_hosts,
            analysis: Analysis::from_env()?,
            daily_analyses: limit
                .parse()
                .map_err(|error| format!("FOOD_DAILY_ANALYSES={limit}: {error}"))?,
            products: Products::from_env()?,
            shortcut_wait: SHORTCUT_WAIT,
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

impl Products {
    fn from_env() -> Result<Option<Self>, String> {
        match var("FOOD_OPEN_FOOD_FACTS").as_deref() {
            None | Some("on") => {}
            Some("off") => return Ok(None),
            Some(other) => {
                return Err(format!("FOOD_OPEN_FOOD_FACTS={other}: must be on or off"));
            }
        }
        // What stands in for them stands in for both.
        let (base_url, search_url) = match var("FOOD_OPEN_FOOD_FACTS_URL") {
            Some(url) => (url.clone(), url),
            None => (
                "https://world.openfoodfacts.org".to_owned(),
                "https://search.openfoodfacts.org".to_owned(),
            ),
        };
        if !is_safe(&base_url) {
            return Err("FOOD_OPEN_FOOD_FACTS_URL must be https:// or http://127.0.0.1".to_owned());
        }
        Ok(Some(Self {
            base_url,
            search_url,
            timeout: PRODUCT_TIMEOUT,
        }))
    }
}

/// Also for commands that need nothing else.
pub fn is_only_google() -> Result<bool, String> {
    only_google(var("FOOD_LOGIN").as_deref())
}

fn only_google(login: Option<&str>) -> Result<bool, String> {
    match login {
        None | Some("password") => Ok(false),
        Some("google") => Ok(true),
        Some(other) => Err(format!(
            "FOOD_LOGIN={other}: must be password or google; password, which is also what is \
             used without it, allows both"
        )),
    }
}

impl Google {
    fn read(
        var: impl Fn(&str) -> Option<String>,
        public_hosts: &[String],
    ) -> Result<Option<Self>, String> {
        let only = only_google(var("FOOD_LOGIN").as_deref())?;
        let known = (
            var("FOOD_GOOGLE_CLIENT_ID"),
            var("FOOD_GOOGLE_CLIENT_SECRET"),
        );
        let (client_id, client_secret) = match known {
            (Some(id), Some(secret)) => (id, secret),
            (None, None) if !only => return Ok(None),
            // Else nobody could ever log in, or somebody would wonder why.
            _ => {
                return Err("a login by Google needs both FOOD_GOOGLE_CLIENT_ID and \
                            FOOD_GOOGLE_CLIENT_SECRET"
                    .to_owned());
            }
        };
        let base_url = var("FOOD_GOOGLE_URL");
        if let Some(url) = &base_url
            && !(is_safe(url) && url.starts_with("http://"))
        {
            // Whoever answers there may log in as anybody.
            return Err(
                "FOOD_GOOGLE_URL is only for tests and must be http://127.0.0.1".to_owned(),
            );
        }
        let is_reachable = public_hosts
            .iter()
            .any(|host| crate::google::back_to(host).is_some());
        if base_url.is_none() && !is_reachable {
            let why = "a login by Google needs FOOD_PUBLIC_HOST with a host name, as Google sends \
                       browsers back only to https:// and not to an IP address";
            if only {
                return Err(why.to_owned());
            }
            tracing::warn!("{why}: it is not offered");
            return Ok(None);
        }
        Ok(Some(Self {
            client_id,
            client_secret,
            base_url,
            timeout: GOOGLE_TIMEOUT,
            only,
        }))
    }
}

/// One name, or several divided by commas.
fn all_as_sent(hosts: &str) -> Result<Vec<String>, String> {
    hosts.split(',').map(|host| as_sent(host.trim())).collect()
}

/// The host as browsers send it, which leave out the port 443. Anything else
/// would never match, and every page would be refused.
fn as_sent(host: &str) -> Result<String, String> {
    let (name, port) = match host.split_once(':') {
        Some((name, port)) => (name, Some(port)),
        None => (host, None),
    };
    let good_name = name.starts_with(|c: char| c.is_ascii_alphanumeric())
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-._".contains(c));
    let good_port = port.is_none_or(|port| {
        !port.starts_with(['0', '+']) && port.parse::<u16>().is_ok_and(|port| port != 443)
    });
    if good_name && good_port {
        Ok(host.to_lowercase())
    } else {
        Err(format!(
            "FOOD_PUBLIC_HOST: \"{host}\" must be only the host name, such as food.example.com, \
             without https://, a path or spaces; a port only when it is not 443, such as \
             food.example.com:8443; several names are divided by commas"
        ))
    }
}

/// Neither the key and the photos nor what somebody eats may travel in the
/// open.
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
    fn the_public_host_is_what_a_browser_sends() {
        for (given, sent) in [
            ("Food.Example.com", "food.example.com"),
            ("food.example.com:8443", "food.example.com:8443"),
            ("192.0.2.10:8080", "192.0.2.10:8080"),
        ] {
            assert_eq!(as_sent(given).as_deref(), Ok(sent));
        }
        for bad in [
            "https://food.example.com",
            "food.example.com/",
            "food.example.com/food",
            " food.example.com",
            "food.example.com ",
            "\"food.example.com\"",
            "food.example.com:",
            "food.example.com:443",
            "food.example.com:https",
            "food.example.com:99999",
            ":8443",
            "jídlo.example.com",
            " ",
        ] {
            let error = as_sent(bad).expect_err(bad);
            assert!(error.contains("FOOD_PUBLIC_HOST"), "{error}");
        }
    }

    #[test]
    fn there_may_be_several_public_hosts() {
        for (given, sent) in [
            ("Food.example.com", vec!["food.example.com"]),
            (
                "food.example.com,Food.example.com:8444",
                vec!["food.example.com", "food.example.com:8444"],
            ),
            (
                " food.example.com , other.example.com ",
                vec!["food.example.com", "other.example.com"],
            ),
        ] {
            let sent = sent.into_iter().map(str::to_owned).collect();
            assert_eq!(all_as_sent(given), Ok(sent), "{given}");
        }
        for (given, wrong) in [
            (
                "food.example.com,other.example.com:443",
                "other.example.com:443",
            ),
            (
                "https://food.example.com, other.example.com",
                "https://food.example.com",
            ),
            (
                "food.example.com other.example.com",
                "food.example.com other.example.com",
            ),
            ("food.example.com,", ""),
            (",food.example.com", ""),
            ("food.example.com, ,other.example.com", ""),
            (" ", ""),
        ] {
            let error = all_as_sent(given).expect_err(given);
            let named = format!("FOOD_PUBLIC_HOST: \"{wrong}\" must");
            assert!(error.starts_with(&named), "{error}");
        }
    }

    #[test]
    fn google_is_offered_only_where_it_can_work() {
        let id = ("FOOD_GOOGLE_CLIENT_ID", "1-test");
        let secret = ("FOOD_GOOGLE_CLIENT_SECRET", "tajemstvi");
        let only = ("FOOD_LOGIN", "google");
        let read = |set: &[(&str, &str)], hosts: &[&str]| {
            let var = |name: &str| {
                let found = set.iter().find(|(known, _)| *known == name);
                found.map(|(_, value)| (*value).to_owned())
            };
            let hosts: Vec<_> = hosts.iter().map(|host| (*host).to_owned()).collect();
            Google::read(var, &hosts).map(|google| google.map(|google| google.only))
        };
        let host = &["food.example.com"];
        assert_eq!(read(&[], host), Ok(None));
        assert_eq!(read(&[id, secret], host), Ok(Some(false)));
        assert_eq!(read(&[id, secret, only], host), Ok(Some(true)));
        for unreachable in [&[] as &[&str], &["192.0.2.10:8443"]] {
            assert_eq!(read(&[id, secret], unreachable), Ok(None));
            assert!(read(&[id, secret, only], unreachable).is_err());
        }
        for wrong in [
            &[id] as &[_],
            &[secret],
            &[only],
            &[id, secret, ("FOOD_LOGIN", "Google")],
            &[id, secret, ("FOOD_GOOGLE_URL", "https://example.com")],
            &[id, secret, ("FOOD_GOOGLE_URL", "http://example.com")],
        ] {
            let error = read(wrong, host).expect_err("refused");
            assert!(!error.contains("tajemstvi"), "{error}");
        }
        let fake = ("FOOD_GOOGLE_URL", "http://127.0.0.1:8599");
        assert_eq!(read(&[id, secret, fake], &[]), Ok(Some(false)));
    }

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
