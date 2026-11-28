use app::{Answer, Application, Key};
use axum::extract::rejection::JsonRejection;
use axum::extract::{DefaultBodyLimit, MatchedPath, Request};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use ports::store::Store;
use ports::{ContactError, Contacts, StoreError};
use serde::Serialize;
use serde_json::json;
use tracing::field::Empty;
use tracing::{Instrument, Span};

mod contacts;
mod payments;
mod tasks;

const BODY_LIMIT: usize = 16 * 1024;
const IDEMPOTENCY_KEY: &str = "idempotency-key";

pub fn router<K: Store + Contacts + 'static>(application: Application<K>) -> Router {
    Router::new()
        .route("/contacts", post(contacts::create::<K>))
        .route("/contacts/{id}", get(contacts::read::<K>))
        .route("/tasks", post(tasks::add::<K>))
        .route("/tasks/{id}", get(tasks::read::<K>))
        .route("/tasks/{id}/complete", post(tasks::complete::<K>))
        .route("/payments", post(payments::charge::<K>))
        .route("/payments/{id}", get(payments::read::<K>))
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
    Invalid(&'static str),
    Refused(&'static str),
    NotFound,
    MissingKey,
    Unreadable(JsonRejection),
    Store(StoreError),
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        match self {
            ApiError::Invalid(field) => (StatusCode::UNPROCESSABLE_ENTITY, Json(json!({ "invalid": field }))).into_response(),
            ApiError::Refused(refusal) => (StatusCode::CONFLICT, Json(json!({ "refusal": refusal }))).into_response(),
            ApiError::NotFound => StatusCode::NOT_FOUND.into_response(),
            ApiError::MissingKey => (StatusCode::BAD_REQUEST, Json(json!({ "missing": IDEMPOTENCY_KEY }))).into_response(),
            ApiError::Unreadable(rejection) => rejection.into_response(),
            ApiError::Store(StoreError::Unavailable { .. } | StoreError::Contended { .. }) => StatusCode::SERVICE_UNAVAILABLE.into_response(),
            ApiError::Store(defect @ (StoreError::Corrupt { .. } | StoreError::Unencodable { .. })) => {
                tracing::error!(?defect, "defect");
                StatusCode::INTERNAL_SERVER_ERROR.into_response()
            }
        }
    }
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
            ContactError::IdTaken => ApiError::Refused("IdTaken"),
            ContactError::EmailTaken => ApiError::Refused("EmailTaken"),
            ContactError::Store(error) => ApiError::Store(error),
        }
    }
}

trait Refusal {
    fn name(self) -> &'static str;
}

#[derive(Serialize)]
struct Versioned {
    version: u64,
}

fn accepted<J: Refusal>(answer: Answer<J>) -> Result<Json<Versioned>, ApiError> {
    match answer {
        Answer::Accepted(version) => Ok(Json(Versioned { version: version.get() })),
        Answer::Refused(refusal) => Err(ApiError::Refused(refusal.name())),
    }
}

fn key(headers: &HeaderMap) -> Option<Key> {
    headers
        .get(IDEMPOTENCY_KEY)
        .and_then(|value: &HeaderValue| value.to_str().ok())
        .filter(|text: &&str| !text.is_empty())
        .map(Key::new)
}

fn required_key(headers: &HeaderMap) -> Result<Key, ApiError> {
    key(headers).ok_or(ApiError::MissingKey)
}
