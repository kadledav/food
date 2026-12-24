//! The one error type of the app and how it looks to the browser.

use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use rusqlite::ErrorCode;
use serde_json::json;

use crate::diet::at_most;
use crate::nutrition::Item;
use crate::text::decimal;

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("nepřihlášeno")]
    LoggedOut,
    /// The key of a shortcut is missing, wrong or was deleted.
    #[error("klíč pro Zkratky neplatí")]
    WrongKey,
    /// The page belongs to somebody else than who is logged in.
    #[error("přihlášený je někdo jiný")]
    OtherUser,
    #[error("jen pro správce")]
    Forbidden,
    #[error("nenalezeno")]
    NotFound,
    /// The message is shown to the user as it is.
    #[error("{0}")]
    Invalid(String),
    /// The page is out of date: the browser reloads it and shows the message.
    #[error("{0}")]
    Conflict(String),
    /// It may be a mistake: the browser asks the user and repeats the request
    /// with `sure`.
    #[error("{message}")]
    Doubt { code: &'static str, message: String },
    /// A barcode stands for something else than the page showed; what would be
    /// written now.
    #[error("kód teď znamená {}", .0.name)]
    OtherProduct(Box<Item>),
    /// Only for who proves again who they are.
    #[error("chybí ověření, kdo to dělá")]
    ProofNeeded,
    /// The password is right, but the account wants a code too.
    #[error("chybí kód druhého kroku")]
    CodeNeeded,
    /// Of the second step; with the time of the server, whose clock may be the
    /// reason.
    #[error("kód druhého kroku nesouhlasí")]
    WrongCode { now: i64 },
    /// A browser came back from Google without the attempt it belongs to: it is
    /// over, ended already, or began in another browser.
    #[error("neznámý pokus o přihlášení přes Google")]
    LostAttempt,
    /// Another server does not do its part. Shown as it is.
    #[error("{0}")]
    Unavailable(String),
    /// The weight of a day is not the one that the page knew; the stored one
    /// in kg.
    #[error("váha toho dne se mezitím změnila")]
    WeightChanged(Option<f64>),
    /// The same for the waist, in cm.
    #[error("pas toho dne se mezitím změnil")]
    WaistChanged(Option<f64>),
    /// Too many attempts; seconds until the next one.
    #[error("další pokus za {0} s")]
    Wait(i64),
    /// More at once than one user may have. Shown as it is.
    #[error("{0}")]
    TooMany(String),
    #[error("databáze: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("vnitřní chyba: {0}")]
    Internal(String),
}

impl AppError {
    pub fn invalid(message: impl Into<String>) -> Self {
        Self::Invalid(message.into())
    }

    pub fn conflict(message: impl Into<String>) -> Self {
        Self::Conflict(message.into())
    }

    /// Something was changed since the page was loaded.
    pub fn stale() -> Self {
        Self::conflict("Mezitím se to změnilo. Načti to znovu.")
    }

    /// What to log where the message might tell what is in the diary: one about
    /// a value that cannot be read quotes it.
    pub fn kind(&self) -> String {
        match self {
            Self::Db(error) => error.sqlite_error().map_or_else(
                || "a stored value cannot be read".to_owned(),
                ToString::to_string,
            ),
            _ => "an internal error".to_owned(),
        }
    }

    pub fn internal(error: impl std::fmt::Display) -> Self {
        Self::Internal(error.to_string())
    }

    /// What the user is told. A failure of the server is also logged.
    pub fn answer(&self) -> (StatusCode, String) {
        match self {
            Self::LoggedOut => (StatusCode::UNAUTHORIZED, "Nejdřív se přihlas.".to_owned()),
            Self::OtherUser => (
                StatusCode::UNAUTHORIZED,
                "Mezitím se přihlásil někdo jiný. Načti aplikaci znovu.".to_owned(),
            ),
            Self::WrongKey => (
                StatusCode::UNAUTHORIZED,
                "Klíč už neplatí. V aplikaci v Nastavení vytvoř nový.".to_owned(),
            ),
            Self::Forbidden => (StatusCode::FORBIDDEN, "Tohle může jen správce.".to_owned()),
            Self::NotFound => (
                StatusCode::NOT_FOUND,
                "Tohle už v aplikaci není.".to_owned(),
            ),
            Self::Invalid(message) => (StatusCode::UNPROCESSABLE_ENTITY, message.clone()),
            // Shown only by pages of older versions, the present ones ask for the code.
            Self::ProofNeeded => (
                StatusCode::UNPROCESSABLE_ENTITY,
                "Tohle chce pro jistotu i tvoje heslo. Načti stránku znovu, pak se na něj zeptá."
                    .to_owned(),
            ),
            Self::CodeNeeded => (
                StatusCode::UNPROCESSABLE_ENTITY,
                "Tenhle účet chce i kód z aplikace s hesly. Načti stránku znovu, pak se na \
                 něj zeptá."
                    .to_owned(),
            ),
            Self::WrongCode { .. } => (
                StatusCode::UNPROCESSABLE_ENTITY,
                "Kód nesouhlasí, nebo už byl použitý. Počkej na další a zkus ten.".to_owned(),
            ),
            Self::LostAttempt => (
                StatusCode::CONFLICT,
                "Přihlášení přes Google už neplatí, nebo začalo v jiném prohlížeči. Zkus to \
                 znovu."
                    .to_owned(),
            ),
            Self::Unavailable(message) => (StatusCode::SERVICE_UNAVAILABLE, message.clone()),
            Self::Doubt { message, .. } => (StatusCode::CONFLICT, message.clone()),
            Self::Conflict(message) => (StatusCode::CONFLICT, message.clone()),
            Self::OtherProduct(item) => (
                StatusCode::CONFLICT,
                format!(
                    "Kód mezitím znamená něco jiného: {}, {} g tuku. Zkontroluj to.",
                    item.name,
                    at_most(&item.values, "až ")
                ),
            ),
            Self::WeightChanged(stored) => (
                StatusCode::CONFLICT,
                stored.map_or_else(
                    || "Váha z toho dne je mezitím smazaná.".to_owned(),
                    |kg| {
                        format!(
                            "Pro ten den je mezitím uložená jiná váha, {} kg.",
                            decimal(kg)
                        )
                    },
                ),
            ),
            Self::WaistChanged(stored) => (
                StatusCode::CONFLICT,
                stored.map_or_else(
                    || "Pas z toho dne je mezitím smazaný.".to_owned(),
                    |cm| {
                        format!(
                            "Pro ten den je mezitím uložený jiný pas, {} cm.",
                            decimal(cm)
                        )
                    },
                ),
            ),
            Self::TooMany(message) => (StatusCode::TOO_MANY_REQUESTS, message.clone()),
            Self::Wait(seconds) => (
                StatusCode::TOO_MANY_REQUESTS,
                format!("Příliš mnoho pokusů. Zkus to znovu za {seconds} s."),
            ),
            Self::Db(error) if error.sqlite_error_code() == Some(ErrorCode::DiskFull) => {
                tracing::error!("the disk of the database is full, nothing can be written");
                (
                    StatusCode::INSUFFICIENT_STORAGE,
                    "Na serveru došlo místo na disku. Zápis se neuložil.".to_owned(),
                )
            }
            Self::Db(_) | Self::Internal(_) => {
                tracing::error!(error = %self, "request failed");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Na serveru se něco pokazilo. Podrobnosti jsou v logu.".to_owned(),
                )
            }
        }
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, message) = self.answer();
        let body = match &self {
            Self::OtherUser => json!({ "message": message, "code": "other_user" }),
            Self::ProofNeeded => json!({ "message": message, "code": "proof_needed" }),
            Self::CodeNeeded => json!({ "message": message, "code": "code_needed" }),
            Self::WrongCode { now } => {
                json!({ "message": message, "code": "wrong_code", "now": now })
            }
            Self::LostAttempt => json!({ "message": message, "code": "lost_attempt" }),
            Self::Doubt { code, .. } => json!({ "message": message, "code": code }),
            Self::OtherProduct(item) => {
                json!({ "message": message, "code": "other_product", "item": item })
            }
            Self::WeightChanged(stored) => {
                json!({ "message": message, "code": "weight_changed", "stored": stored })
            }
            Self::WaistChanged(stored) => {
                json!({ "message": message, "code": "waist_changed", "stored": stored })
            }
            _ => json!({ "message": message }),
        };
        (status, Json(body)).into_response()
    }
}
