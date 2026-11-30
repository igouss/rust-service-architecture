use app::{Answer, Key, Loaded};
use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, post};
use axum::{Json, Router};
use domain::Id;
use http_kit::{ApiError, Versioned};
use payments_app::UseCase;
use payments_domain::{Amount, Charge, Payment, PaymentRefusal};
use ports::store::Store;
use serde::{Deserialize, Serialize};

pub fn routes<K: Store + 'static>(payments: UseCase<K>) -> Router {
    Router::new()
        .route("/payments", post(charge::<K>))
        .route("/payments/{id}", get(read::<K>))
        .with_state(payments)
}

#[derive(Deserialize)]
pub struct Cents {
    amount_cents: u64,
}

#[derive(Serialize)]
pub struct PaymentBody {
    state: &'static str,
}

fn refusal(refusal: PaymentRefusal) -> &'static str {
    match refusal {
        PaymentRefusal::AlreadyRequested => "AlreadyRequested",
        PaymentRefusal::NotCharging => "NotCharging",
    }
}

async fn charge<K: Store>(
    State(payments): State<UseCase<K>>,
    headers: HeaderMap,
    body: Result<Json<Cents>, JsonRejection>,
) -> Result<(StatusCode, Json<Versioned>), ApiError> {
    let key: Key = http_kit::required_key(&headers)?;
    let Json(body): Json<Cents> = body?;
    let amount: Amount = Amount::new(body.amount_cents).ok_or(ApiError::Invalid(vec!["amount_cents"]))?;
    let answer: Answer<PaymentRefusal> = payments.charge(&Id::new(key.as_str()), Charge { amount }, &key).await?;
    Ok((StatusCode::CREATED, http_kit::accepted(answer, refusal)?))
}

async fn read<K: Store>(State(payments): State<UseCase<K>>, Path(id): Path<String>) -> Result<Json<PaymentBody>, ApiError> {
    let loaded: Loaded<Payment> = payments.payment(&Id::new(id)).await?;
    let state: &'static str = match loaded.state() {
        Payment::Absent => return Err(ApiError::NotFound),
        Payment::Charging { .. } => "Charging",
        Payment::Charged { .. } => "Charged",
        Payment::Failed { .. } => "Failed",
    };
    Ok(Json(PaymentBody { state }))
}
