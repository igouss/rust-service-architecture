use axum::http::StatusCode;
use axum::Router;
use ports::store::{RawCommit, RawCommitted, Store};
use ports::{StoreError, Version};

use crate::support::{add_task, create_contact, get, logged, served, service, Contending, Failing, Reply, Service, A};

fn unavailable() -> Failing {
    Failing(StoreError::Unavailable {
        cause: "pool exhausted".to_string(),
    })
}

#[tokio::test]
async fn a_store_that_is_unavailable_answers_503() {
    let router: Router = served(unavailable());
    let reply: Reply = get(&router, "/tasks").await;
    assert_eq!(reply.status, StatusCode::SERVICE_UNAVAILABLE);
}

#[tokio::test]
async fn a_contacts_store_that_is_unavailable_answers_503() {
    let router: Router = served(unavailable());
    let reply: Reply = create_contact(&router, A, "Ada", "ada@example.com").await;
    assert_eq!(reply.status, StatusCode::SERVICE_UNAVAILABLE);
}

#[tokio::test]
async fn a_stream_that_stays_contended_answers_503() {
    let router: Router = served(Contending);
    let reply: Reply = add_task(&router, A, "Write the report").await;
    assert_eq!(reply.status, StatusCode::SERVICE_UNAVAILABLE);
}

#[tokio::test]
async fn a_value_the_store_cannot_encode_answers_500() {
    let router: Router = served(Failing(StoreError::Unencodable {
        what: "task".to_string(),
        cause: "no".to_string(),
    }));
    let reply: Reply = get(&router, "/tasks").await;
    assert_eq!(reply.status, StatusCode::INTERNAL_SERVER_ERROR);
}

async fn corrupt(service: &Service) {
    let garbage: RawCommit = RawCommit {
        lifecycle: "payment",
        stream: A.to_string(),
        read: Version::ZERO,
        state: "garbage".to_string(),
        entries: Vec::new(),
        claims: Vec::new(),
        key: None,
    };
    let _done: RawCommitted = service.store.commit(garbage).await.expect("committed");
}

#[tokio::test]
async fn a_stored_state_that_fails_to_load_answers_500() {
    let service: Service = service();
    corrupt(&service).await;
    let reply: Reply = get(&service.router, &format!("/payments/{A}")).await;
    assert_eq!(reply.status, StatusCode::INTERNAL_SERVER_ERROR);
}

#[tokio::test]
async fn a_stored_state_that_fails_to_load_is_logged_as_a_defect() {
    let service: Service = service();
    corrupt(&service).await;
    get(&service.router, &format!("/payments/{A}")).await;
    assert!(
        logged().contains("ERROR request{method=GET route=/payments/{id}}: adapter_http: defect"),
        "{}",
        logged()
    );
}

#[tokio::test]
async fn each_request_is_logged_with_its_route_and_outcome() {
    let service: Service = service();
    add_task(&service.router, A, "Write the report").await;
    assert!(logged().contains("request{method=POST route=/tasks outcome=201}"), "{}", logged());
}
