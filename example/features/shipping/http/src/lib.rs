use app::Loaded;
use axum::extract::{Path, State};
use axum::routing::get;
use axum::{Json, Router};
use domain::Id;
use http_kit::ApiError;
use ports::store::Store;
use serde::Serialize;
use shipping_app::UseCase;
use shipping_domain::Shipment;

pub fn routes<K: Store + 'static>(shipping: UseCase<K>) -> Router {
    Router::new().route("/shipments/{id}", get(read::<K>)).with_state(shipping)
}

#[derive(Serialize)]
pub struct ShipmentBody {
    shipped: bool,
}

async fn read<K: Store>(State(shipping): State<UseCase<K>>, Path(id): Path<String>) -> Result<Json<ShipmentBody>, ApiError> {
    let loaded: Loaded<Shipment> = shipping.shipment(&Id::new(id)).await?;
    let shipped: bool = match loaded.state() {
        Shipment::Absent => false,
        Shipment::Shipped => true,
    };
    Ok(Json(ShipmentBody { shipped }))
}
