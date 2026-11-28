use app::Answer;
use domain::shipment::{Ship, Shipment, ShipmentRefusal};
use domain::Id;
use serde_json::json;

use axum::http::{Method, StatusCode};

use crate::support::{authorize, capture, get, send, service, Reply, Service, A, KEY};

#[tokio::test]
async fn an_authorize_answers_201_with_version_1() {
    let service: Service = service();
    let reply: Reply = authorize(&service.router, A, 500).await;
    assert_eq!((reply.status, reply.body), (StatusCode::CREATED, json!({ "version": 1 })));
}

#[tokio::test]
async fn an_authorize_of_zero_cents_answers_422_naming_the_amount() {
    let service: Service = service();
    let reply: Reply = authorize(&service.router, A, 0).await;
    assert_eq!(
        (reply.status, reply.body),
        (StatusCode::UNPROCESSABLE_ENTITY, json!({ "invalid": ["amount_cents"] }))
    );
}

#[tokio::test]
async fn an_authorize_without_an_idempotency_key_answers_400() {
    let service: Service = service();
    let reply: Reply = send(&service.router, Method::POST, "/payments", &[], Some(json!({ "amount_cents": 500 }))).await;
    assert_eq!((reply.status, reply.body), (StatusCode::BAD_REQUEST, json!({ "header": KEY })));
}

#[tokio::test]
async fn a_capture_within_the_authorization_answers_200_with_the_next_version() {
    let service: Service = service();
    authorize(&service.router, A, 500).await;
    let reply: Reply = capture(&service.router, A, 500).await;
    assert_eq!((reply.status, reply.body), (StatusCode::OK, json!({ "version": 2 })));
}

#[tokio::test]
async fn a_capture_over_the_authorization_answers_409_exceeds_authorization() {
    let service: Service = service();
    authorize(&service.router, A, 500).await;
    let reply: Reply = capture(&service.router, A, 501).await;
    assert_eq!((reply.status, reply.body), (StatusCode::CONFLICT, json!({ "refusal": "ExceedsAuthorization" })));
}

#[tokio::test]
async fn a_capture_of_an_unauthorized_payment_answers_409_not_authorized() {
    let service: Service = service();
    let reply: Reply = capture(&service.router, A, 500).await;
    assert_eq!((reply.status, reply.body), (StatusCode::CONFLICT, json!({ "refusal": "NotAuthorized" })));
}

#[tokio::test]
async fn a_capture_of_zero_cents_answers_422_naming_the_amount() {
    let service: Service = service();
    authorize(&service.router, A, 500).await;
    let reply: Reply = capture(&service.router, A, 0).await;
    assert_eq!(
        (reply.status, reply.body),
        (StatusCode::UNPROCESSABLE_ENTITY, json!({ "invalid": ["amount_cents"] }))
    );
}

#[tokio::test]
async fn an_authorized_payment_reads_as_authorized() {
    let service: Service = service();
    authorize(&service.router, A, 500).await;
    let reply: Reply = get(&service.router, &format!("/payments/{A}")).await;
    assert_eq!((reply.status, reply.body), (StatusCode::OK, json!({ "state": "Authorized" })));
}

#[tokio::test]
async fn a_captured_payment_reads_as_charging() {
    let service: Service = service();
    authorize(&service.router, A, 500).await;
    capture(&service.router, A, 500).await;
    let reply: Reply = get(&service.router, &format!("/payments/{A}")).await;
    assert_eq!((reply.status, reply.body), (StatusCode::OK, json!({ "state": "Charging" })));
}

#[tokio::test]
async fn an_unknown_payment_reads_as_404() {
    let service: Service = service();
    let reply: Reply = get(&service.router, &format!("/payments/{A}")).await;
    assert_eq!(reply.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_shipment_not_yet_made_reads_as_not_shipped() {
    let service: Service = service();
    let reply: Reply = get(&service.router, &format!("/shipments/{A}")).await;
    assert_eq!((reply.status, reply.body), (StatusCode::OK, json!({ "shipped": false })));
}

#[tokio::test]
async fn a_shipment_made_reads_as_shipped() {
    let service: Service = service();
    let _answer: Answer<ShipmentRefusal> = app::handle(service.store.as_ref(), &Id::<Shipment>::new(A), Ship, None).await.expect("shipped");
    let reply: Reply = get(&service.router, &format!("/shipments/{A}")).await;
    assert_eq!((reply.status, reply.body), (StatusCode::OK, json!({ "shipped": true })));
}
