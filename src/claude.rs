//! The client of the Claude API. Every request stands alone: no history and
//! nothing about the user besides what `Request` says.

#[cfg(test)]
mod comparison;
mod output;
mod prompt;
mod usage;

use std::time::Duration;

use anthropic::types::beta::messages::{
    BetaBase64ImageSourceMediaType, BetaContentBlock, BetaContentBlockParam, BetaEffortLevel,
    BetaFallbacksParam, BetaImageBlockParam, BetaJsonOutputFormat, BetaMessage, BetaMessageParam,
    BetaOutputConfig, BetaStopReason, MessageCreateParams,
};
use anthropic::{ApiErrorKind, CallError, Client};
use serde_json::Value;

use crate::config::Analysis;
use crate::estimate::{Failure, Reply, Request, Task};
use crate::models::{Effort, Presets, Worker};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// Far more than `max_tokens` can fill.
const MAX_RESPONSE_BYTES: usize = 1024 * 1024;
const FALLBACK_BETA: &str = "server-side-fallback-2026-07-01";

pub struct Claude {
    client: Client,
    presets: Presets,
}

/// What the model is told to do with a request, and the shape of its answer.
#[derive(Clone)]
struct Instructions {
    system: String,
    schema: Value,
}

impl Instructions {
    fn of(request: &Request) -> Self {
        Self {
            system: prompt::system(request),
            schema: prompt::schema(request),
        }
    }
}

impl Claude {
    pub fn new(settings: Analysis) -> Result<Self, String> {
        let presets = Presets::from(&settings);
        let mut client = Client::builder()
            .api_key(settings.api_key)
            .timeout(settings.timeout)
            .connect_timeout(CONNECT_TIMEOUT)
            .max_response_bytes(MAX_RESPONSE_BYTES)
            // A repeated request may be paid twice, so only the user repeats.
            .max_retries(0)
            // Photos and the key go only where the settings say.
            .max_redirects(0);
        if let Some(url) = settings.base_url {
            client = client.base_url(url);
        }
        Ok(Self {
            client: client.build().map_err(|error| error.to_string())?,
            presets,
        })
    }

    pub async fn estimate(&self, request: Request) -> Reply {
        let (task, diet) = (request.task, request.diet);
        let amendment = request.amendment.clone();
        let told = Instructions::of(&request);
        let message = match self.ask(request, told).await {
            Ok(message) => message,
            Err(failure) => {
                return Reply {
                    outcome: Err(failure),
                    paid: None,
                };
            }
        };
        Reply {
            outcome: answer(&message).and_then(|answer| match amendment {
                Some(amendment) => output::read_corrected(&amendment, diet, &answer),
                None => output::read(task, diet, &answer),
            }),
            // Also when it is of no use.
            paid: Some(usage::paid(&message)),
        }
    }

    async fn ask(&self, request: Request, told: Instructions) -> Result<BetaMessage, Failure> {
        let params = self.params(request, told);
        let answer = self.client.beta().messages().create(params).await;
        answer.map_err(|error| failure(&error))
    }

    fn params(&self, request: Request, told: Instructions) -> MessageCreateParams {
        let Worker { model, effort } =
            self.presets
                .worker(&request.models, request.task, request.precise);
        // An answer has a few hundred tokens for a meal. A whole menu or a long
        // recipe has about 3000, and up to 1000 more for the details of its
        // items (30 at most); the rest is for thinking, which counts in.
        // More than 16000 would not come before the timeout anyway.
        let max_tokens = match (request.task, effort) {
            (Task::Meal | Task::Label, Effort::Low | Effort::Medium) => 8_000,
            (Task::Meal | Task::Label, Effort::High) | (Task::Dishes | Task::Recipe, _) => 16_000,
        };
        let effort = match effort {
            Effort::Low => BetaEffortLevel::Low,
            Effort::Medium => BetaEffortLevel::Medium,
            Effort::High => BetaEffortLevel::High,
        };
        let Instructions { system, schema } = told;
        let data = prompt::data(&request);
        let mut content: Vec<BetaContentBlockParam> = Vec::with_capacity(request.photos.len() + 1);
        // Each is freed as soon as it is encoded.
        for photo in request.photos {
            let jpeg = BetaBase64ImageSourceMediaType::Jpeg;
            content.push(BetaImageBlockParam::from_bytes(photo, jpeg).into());
        }
        content.push(BetaContentBlockParam::text(data));
        let params = MessageCreateParams::new(
            model.as_str(),
            [BetaMessageParam::user(content)],
            max_tokens,
        )
        .system(system)
        .output_config(
            BetaOutputConfig::new()
                .effort(effort)
                .format(BetaJsonOutputFormat::new(schema)),
        );
        // Haiku has no fallback for declined requests.
        if model.contains("haiku") {
            params
        } else {
            params
                .add_beta(FALLBACK_BETA)
                .fallbacks(BetaFallbacksParam::Default)
        }
    }
}

/// The text of a finished message.
fn answer(message: &BetaMessage) -> Result<String, Failure> {
    let stop = message.stop_reason.as_ref();
    let failure = match stop {
        Some(BetaStopReason::EndTurn | BetaStopReason::StopSequence) => None,
        Some(BetaStopReason::Refusal) => Some(Failure::Refused),
        Some(BetaStopReason::MaxTokens | BetaStopReason::ModelContextWindowExceeded) => {
            Some(Failure::TooLong)
        }
        // `schema_enforcement_failed` and whatever comes in the future.
        _ => Some(Failure::Unusable),
    };
    if let Some(failure) = failure {
        let stop = stop.map_or("none", BetaStopReason::as_str);
        tracing::warn!(stop, "the model did not finish an estimate");
        return Err(failure);
    }
    // What is before a fallback comes from the model that declined.
    let begin = message
        .content
        .iter()
        .rposition(|block| block.kind() == "fallback")
        .map_or(0, |fallback| fallback + 1);
    Ok(message.content[begin..]
        .iter()
        .filter_map(|block| match block {
            BetaContentBlock::Text(block) => Some(block.text.as_str()),
            _ => None,
        })
        .collect())
}

/// The API has one status for a photo that it cannot read, for an account
/// without credit or over the limit that its owner set in the Claude Console,
/// and for wrong parameters; only the text tells them apart.
fn bad_request(message: &str) -> Failure {
    let message = message.to_lowercase();
    if message.contains("credit balance") {
        tracing::warn!("the account of the API has no credit left");
        Failure::BadKey
    } else if message.contains("usage limits") {
        over_the_limit("its owner")
    } else if message.contains("image") && !message.contains("support") {
        // One that takes no images at all is a wrong model, not a wrong photo.
        Failure::BadRequest
    } else {
        Failure::Misconfigured
    }
}

/// `whose` limit it is tells an administrator where to raise it.
fn over_the_limit(whose: &str) -> Failure {
    tracing::warn!(whose, "the monthly spending limit of the API is used up");
    Failure::SpendingLimit
}

/// Too many requests at once, or the highest monthly spending that Anthropic
/// allows the account: that one does not pass in a while.
fn rate_limit(code: Option<&str>) -> Failure {
    if code == Some("enforced_spend_limit_reached") {
        over_the_limit("Anthropic")
    } else {
        Failure::Busy
    }
}

/// Logs what helps to find the cause, never the content of the request.
fn failure(error: &CallError) -> Failure {
    match error {
        CallError::Api(error) => {
            tracing::warn!(
                status = error.status().as_u16(),
                request_id = error.request_id().unwrap_or("none"),
                "the API answered with an error"
            );
            match error.kind() {
                ApiErrorKind::Authentication
                | ApiErrorKind::PaymentRequired
                | ApiErrorKind::PermissionDenied => Failure::BadKey,
                ApiErrorKind::RateLimit => rate_limit(error.error_code().map(|code| code.as_str())),
                ApiErrorKind::Overloaded => Failure::Busy,
                ApiErrorKind::RequestTimeout | ApiErrorKind::GatewayTimeout => Failure::Timeout,
                ApiErrorKind::ContentTooLarge => Failure::BadRequest,
                ApiErrorKind::BadRequest => bad_request(error.message().unwrap_or_default()),
                _ if error.status().is_client_error() || error.status().is_redirection() => {
                    Failure::Misconfigured
                }
                _ => Failure::Unavailable,
            }
        }
        CallError::Timeout(_) => {
            tracing::warn!("the API did not answer in time");
            Failure::Timeout
        }
        CallError::Connection(_) => {
            tracing::warn!("no connection to the API");
            Failure::Unavailable
        }
        CallError::Decode(_) => {
            tracing::warn!("the API sent an unreadable answer");
            Failure::Unusable
        }
        _ => {
            tracing::warn!("the call of the API failed");
            Failure::Unavailable
        }
    }
}

#[cfg(test)]
mod tests {
    use anthropic::ApiError;
    use axum::http::{HeaderMap, Method, StatusCode, Uri};
    use serde_json::json;

    use super::*;

    fn failure_of(status: StatusCode, error: &Value) -> Failure {
        let url = Uri::from_static("http://127.0.0.1/v1/messages");
        let body = json!({ "type": "error", "error": error }).to_string();
        let error = ApiError::new(Method::POST, &url, status, HeaderMap::new(), body);
        failure(&CallError::Api(error))
    }

    #[test]
    fn a_used_up_spending_limit_is_no_wrong_setting_and_no_overload() {
        for message in [
            "You have reached your specified API usage limits. You will regain access on \
             2026-03-01 at 00:00 UTC.",
            "You have reached your specified workspace API usage limits.",
        ] {
            let error = json!({ "type": "invalid_request_error", "message": message });
            let failure = failure_of(StatusCode::BAD_REQUEST, &error);
            assert_eq!(failure, Failure::SpendingLimit, "{message}");
        }
        let limit = |code: &str| {
            let details = json!({ "error_code": code });
            let error = json!({ "type": "rate_limit_error", "message": "x", "details": details });
            failure_of(StatusCode::TOO_MANY_REQUESTS, &error)
        };
        assert_eq!(
            limit("enforced_spend_limit_reached"),
            Failure::SpendingLimit
        );
        assert_eq!(limit("ramp_limit_exceeded"), Failure::Busy);
    }
}
