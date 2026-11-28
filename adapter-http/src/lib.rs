use app::Application;
use axum::extract::rejection::JsonRejection;
use axum::extract::{DefaultBodyLimit, MatchedPath, Request};
use axum::http::header::IF_MATCH;
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use ports::store::Store;
use ports::{ContactError, Contacts, StoreError, Version};
use serde::Serialize;
use serde_json::json;
use tracing::field::Empty;
use tracing::{Instrument, Span};
use uuid::Uuid;

mod contacts;
mod payments;
mod tasks;

pub const BODY_LIMIT: usize = 16 * 1024;

pub const IDEMPOTENCY_KEY: &str = "idempotency-key";

pub fn router<K: Store + Contacts + 'static>(application: Application<K>) -> Router {
    Router::new()
        .route("/contacts", post(contacts::create::<K>).get(contacts::list::<K>))
        .route(
            "/contacts/{id}",
            get(contacts::read::<K>).patch(contacts::rename::<K>).delete(contacts::delete::<K>),
        )
        .route("/tasks", post(tasks::add::<K>).get(tasks::list::<K>))
        .route("/tasks/{id}/complete", post(tasks::complete::<K>))
        .route("/payments", post(payments::authorize::<K>))
        .route("/payments/{id}", get(payments::read::<K>))
        .route("/payments/{id}/capture", post(payments::capture::<K>))
        .route("/shipments/{id}", get(payments::shipment::<K>))
        .layer(DefaultBodyLimit::max(BODY_LIMIT))
        .layer(middleware::from_fn(traced))
        .with_state(application)
}

async fn traced(request: Request, next: Next) -> Response {
    let route: String = request
        .extensions()
        .get::<MatchedPath>()
        .map_or_else(|| request.uri().path().to_string(), |matched: &MatchedPath| matched.as_str().to_string());
    let span: Span = tracing::info_span!("request", method = %request.method(), route = %route, outcome = Empty);
    let response: Response = next.run(request).instrument(span.clone()).await;
    span.record("outcome", response.status().as_u16());
    response
}

enum ApiError {
    Invalid(Vec<&'static str>),
    Refused(&'static str),
    NotFound,
    Conflict,
    PreconditionRequired,
    BadHeader(&'static str),
    Unreadable(JsonRejection),
    Store(StoreError),
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        match self {
            ApiError::Invalid(fields) => (StatusCode::UNPROCESSABLE_ENTITY, Json(json!({ "invalid": fields }))).into_response(),
            ApiError::Refused(refusal) => (StatusCode::CONFLICT, Json(json!({ "refusal": refusal }))).into_response(),
            ApiError::NotFound => problem(StatusCode::NOT_FOUND, "not found"),
            ApiError::Conflict => problem(StatusCode::PRECONDITION_FAILED, "the version in If-Match is not the current one"),
            ApiError::PreconditionRequired => problem(StatusCode::PRECONDITION_REQUIRED, "If-Match is required"),
            ApiError::BadHeader(header) => (StatusCode::BAD_REQUEST, Json(json!({ "header": header }))).into_response(),
            ApiError::Unreadable(rejection) => problem(rejection.status(), &rejection.body_text()),
            ApiError::Store(StoreError::Unavailable { cause }) => {
                tracing::warn!(cause, "store unavailable");
                problem(StatusCode::SERVICE_UNAVAILABLE, "unavailable")
            }
            ApiError::Store(StoreError::Contended { lifecycle, attempts }) => {
                tracing::warn!(lifecycle, attempts, "stream contended");
                problem(StatusCode::SERVICE_UNAVAILABLE, "contended")
            }
            ApiError::Store(defect @ (StoreError::Corrupt { .. } | StoreError::Unencodable { .. })) => {
                tracing::error!(?defect, "defect");
                problem(StatusCode::INTERNAL_SERVER_ERROR, "internal error")
            }
        }
    }
}

fn problem(status: StatusCode, error: &str) -> Response {
    (status, Json(json!({ "error": error }))).into_response()
}

impl From<StoreError> for ApiError {
    fn from(error: StoreError) -> ApiError {
        ApiError::Store(error)
    }
}

impl From<JsonRejection> for ApiError {
    fn from(rejection: JsonRejection) -> ApiError {
        ApiError::Unreadable(rejection)
    }
}

impl From<ContactError> for ApiError {
    fn from(error: ContactError) -> ApiError {
        match error {
            ContactError::NotFound => ApiError::NotFound,
            ContactError::Conflict => ApiError::Conflict,
            ContactError::IdTaken => ApiError::Refused("IdTaken"),
            ContactError::EmailTaken => ApiError::Refused("EmailTaken"),
            ContactError::Store(error) => ApiError::Store(error),
        }
    }
}

trait Refusal {
    fn name(self) -> &'static str;
}

fn accepted<J: Refusal>(answer: app::Answer<J>) -> Result<Versioned, ApiError> {
    match answer {
        app::Answer::Accepted(version) => Ok(Versioned { version: version.get() }),
        app::Answer::Refused(refusal) => Err(ApiError::Refused(refusal.name())),
    }
}

#[derive(Serialize)]
struct Versioned {
    version: u64,
}

fn key(headers: &HeaderMap) -> Result<Option<String>, ApiError> {
    headers
        .get(IDEMPOTENCY_KEY)
        .map(|value: &HeaderValue| {
            value
                .to_str()
                .ok()
                .and_then(|text: &str| Uuid::parse_str(text).ok())
                .map(|uuid: Uuid| uuid.to_string())
                .ok_or(ApiError::BadHeader(IDEMPOTENCY_KEY))
        })
        .transpose()
}

fn required_key(headers: &HeaderMap) -> Result<String, ApiError> {
    key(headers)?.ok_or(ApiError::BadHeader(IDEMPOTENCY_KEY))
}

fn read_version(headers: &HeaderMap) -> Result<Version, ApiError> {
    let value: &HeaderValue = headers.get(IF_MATCH).ok_or(ApiError::PreconditionRequired)?;
    value
        .to_str()
        .ok()
        .and_then(|text: &str| text.trim().trim_matches('"').parse::<u64>().ok())
        .map(Version::new)
        .ok_or(ApiError::BadHeader("if-match"))
}

fn etag(version: Version) -> String {
    format!("\"{}\"", version.get())
}
