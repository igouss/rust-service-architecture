use app::{Answer, Application, Key, Loaded};
use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use domain::payment::{Amount, Charge, Payment, PaymentRefusal};
use domain::shipment::Shipment;
use domain::Id;
use ports::store::Store;
use serde::{Deserialize, Serialize};

use crate::{ApiError, Refusal, Versioned};

#[derive(Deserialize)]
pub struct Cents {
    amount_cents: u64,
}

#[derive(Serialize)]
pub struct PaymentBody {
    state: &'static str,
}

#[derive(Serialize)]
pub struct ShipmentBody {
    shipped: bool,
}

impl Refusal for PaymentRefusal {
    fn name(self) -> &'static str {
        match self {
            PaymentRefusal::AlreadyRequested => "AlreadyRequested",
            PaymentRefusal::NotCharging => "NotCharging",
        }
    }
}

pub async fn charge<K: Store>(
    State(application): State<Application<K>>,
    headers: HeaderMap,
    body: Result<Json<Cents>, JsonRejection>,
) -> Result<(StatusCode, Json<Versioned>), ApiError> {
    let key: Key = crate::required_key(&headers)?;
    let Json(body): Json<Cents> = body?;
    let amount: Amount = Amount::new(body.amount_cents).ok_or(ApiError::Invalid("amount_cents"))?;
    let answer: Answer<PaymentRefusal> = application.handle(&Id::new(key.as_str()), Charge { amount }, Some(&key)).await?;
    Ok((StatusCode::CREATED, crate::accepted(answer)?))
}

pub async fn read<K: Store>(State(application): State<Application<K>>, Path(id): Path<String>) -> Result<Json<PaymentBody>, ApiError> {
    let loaded: Loaded<Payment> = application.payment(&Id::new(id)).await?;
    let state: &'static str = match loaded.state() {
        Payment::Absent => return Err(ApiError::NotFound),
        Payment::Charging { .. } => "Charging",
        Payment::Charged { .. } => "Charged",
        Payment::Failed { .. } => "Failed",
    };
    Ok(Json(PaymentBody { state }))
}

pub async fn shipment<K: Store>(State(application): State<Application<K>>, Path(id): Path<String>) -> Result<Json<ShipmentBody>, ApiError> {
    let loaded: Loaded<Shipment> = application.shipment(&Id::new(id)).await?;
    let shipped: bool = match loaded.state() {
        Shipment::Absent => false,
        Shipment::Shipped => true,
    };
    Ok(Json(ShipmentBody { shipped }))
}
