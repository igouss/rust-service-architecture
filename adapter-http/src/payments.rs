use app::{Application, Key, Loaded};
use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use domain::payment::{Amount, Authorize, Capture, Payment, PaymentRefusal};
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
            PaymentRefusal::AlreadyAuthorized => "AlreadyAuthorized",
            PaymentRefusal::NotAuthorized => "NotAuthorized",
            PaymentRefusal::ExceedsAuthorization => "ExceedsAuthorization",
            PaymentRefusal::NotCharging => "NotCharging",
        }
    }
}

fn amount(cents: Cents) -> Result<Amount, ApiError> {
    Amount::new(cents.amount_cents).ok_or(ApiError::Invalid(vec!["amount_cents"]))
}

pub async fn authorize<K: Store>(
    State(application): State<Application<K>>,
    headers: HeaderMap,
    body: Result<Json<Cents>, JsonRejection>,
) -> Result<(StatusCode, Json<Versioned>), ApiError> {
    let key: String = crate::required_key(&headers)?;
    let Json(body): Json<Cents> = body?;
    let id: Id<Payment> = Id::new(key.as_str());
    let command: Authorize = Authorize { amount: amount(body)? };
    let answer: app::Answer<PaymentRefusal> = application.handle(&id, command, Some(&Key::new(key))).await?;
    Ok((StatusCode::CREATED, Json(crate::accepted(answer)?)))
}

pub async fn capture<K: Store>(
    State(application): State<Application<K>>,
    Path(id): Path<String>,
    headers: HeaderMap,
    body: Result<Json<Cents>, JsonRejection>,
) -> Result<Json<Versioned>, ApiError> {
    let key: Option<Key> = crate::key(&headers)?.map(Key::new);
    let Json(body): Json<Cents> = body?;
    let command: Capture = Capture { amount: amount(body)? };
    let answer: app::Answer<PaymentRefusal> = application.handle(&Id::new(id), command, key.as_ref()).await?;
    Ok(Json(crate::accepted(answer)?))
}

pub async fn read<K: Store>(State(application): State<Application<K>>, Path(id): Path<String>) -> Result<Json<PaymentBody>, ApiError> {
    let loaded: Loaded<Payment> = application.payment(&Id::new(id)).await?;
    let state: &'static str = match loaded.state() {
        Payment::Absent => return Err(ApiError::NotFound),
        Payment::Authorized { .. } => "Authorized",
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
