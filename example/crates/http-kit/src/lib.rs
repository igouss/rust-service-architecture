use app::{Answer, Key};
use axum::extract::rejection::JsonRejection;
use axum::extract::{DefaultBodyLimit, MatchedPath, Request};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::{Json, Router};
use ports::StoreError;
use serde::Serialize;
use serde_json::json;
use tracing::field::Empty;
use tracing::{Instrument, Span};

const BODY_LIMIT: usize = 16 * 1024;
const IDEMPOTENCY_KEY: &str = "idempotency-key";

pub fn service(routes: Router) -> Router {
    routes.layer(DefaultBodyLimit::max(BODY_LIMIT)).layer(middleware::from_fn(traced))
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

pub enum ApiError {
    Invalid(Vec<&'static str>),
    Refused(&'static str),
    NotFound,
    Stale,
    MissingKey,
    Unreadable(JsonRejection),
    Store(StoreError),
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        match self {
            ApiError::Invalid(fields) => (StatusCode::UNPROCESSABLE_ENTITY, Json(json!({ "invalid": fields }))).into_response(),
            ApiError::Refused(refusal) => (StatusCode::CONFLICT, Json(json!({ "refusal": refusal }))).into_response(),
            ApiError::NotFound => StatusCode::NOT_FOUND.into_response(),
            ApiError::Stale => StatusCode::PRECONDITION_FAILED.into_response(),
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

#[derive(Serialize)]
pub struct Versioned {
    version: u64,
}

pub fn accepted<J>(answer: Answer<J>, refusal: fn(J) -> &'static str) -> Result<Json<Versioned>, ApiError> {
    match answer {
        Answer::Accepted(version) => Ok(Json(Versioned { version: version.get() })),
        Answer::Refused(refused) => Err(ApiError::Refused(refusal(refused))),
    }
}

pub fn key(headers: &HeaderMap) -> Option<Key> {
    headers
        .get(IDEMPOTENCY_KEY)
        .and_then(|value: &HeaderValue| value.to_str().ok())
        .filter(|text: &&str| !text.is_empty())
        .map(Key::new)
}

pub fn required_key(headers: &HeaderMap) -> Result<Key, ApiError> {
    key(headers).ok_or(ApiError::MissingKey)
}
