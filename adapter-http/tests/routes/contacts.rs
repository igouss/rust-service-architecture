use axum::http::{Method, StatusCode};
use serde_json::json;

use crate::support::{create_contact, get, raw, send, service, Reply, Service, A, B, C, KEY};

#[tokio::test]
async fn a_create_answers_201_with_the_key_as_the_id_and_version_1() {
    let service: Service = service();
    let reply: Reply = create_contact(&service.router, A, "Ada", "ada@example.com").await;
    assert_eq!((reply.status, reply.body), (StatusCode::CREATED, json!({ "id": A, "version": 1 })));
}

#[tokio::test]
async fn a_create_without_an_idempotency_key_answers_400() {
    let service: Service = service();
    let reply: Reply = send(
        &service.router,
        Method::POST,
        "/contacts",
        &[],
        Some(json!({ "name": "Ada", "email": "ada@example.com" })),
    )
    .await;
    assert_eq!((reply.status, reply.body), (StatusCode::BAD_REQUEST, json!({ "header": KEY })));
}

#[tokio::test]
async fn a_create_whose_key_is_not_a_uuid_answers_400() {
    let service: Service = service();
    let reply: Reply = create_contact(&service.router, "not-a-uuid", "Ada", "ada@example.com").await;
    assert_eq!((reply.status, reply.body), (StatusCode::BAD_REQUEST, json!({ "header": KEY })));
}

#[tokio::test]
async fn a_create_repeated_under_the_same_key_answers_409_id_taken() {
    let service: Service = service();
    create_contact(&service.router, A, "Ada", "ada@example.com").await;
    let reply: Reply = create_contact(&service.router, A, "Ada", "ada@example.com").await;
    assert_eq!((reply.status, reply.body), (StatusCode::CONFLICT, json!({ "refusal": "IdTaken" })));
}

#[tokio::test]
async fn a_create_with_an_email_already_held_answers_409_email_taken() {
    let service: Service = service();
    create_contact(&service.router, A, "Ada", "ada@example.com").await;
    let reply: Reply = create_contact(&service.router, B, "Bea", "ADA@example.com").await;
    assert_eq!((reply.status, reply.body), (StatusCode::CONFLICT, json!({ "refusal": "EmailTaken" })));
}

#[tokio::test]
async fn a_create_with_one_invalid_field_answers_422_naming_it() {
    let service: Service = service();
    let reply: Reply = create_contact(&service.router, A, "Ada", "no-at-sign").await;
    assert_eq!((reply.status, reply.body), (StatusCode::UNPROCESSABLE_ENTITY, json!({ "invalid": ["email"] })));
}

#[tokio::test]
async fn a_create_with_every_field_invalid_answers_422_naming_them_all() {
    let service: Service = service();
    let reply: Reply = create_contact(&service.router, A, " ", "no-at-sign").await;
    assert_eq!(
        (reply.status, reply.body),
        (StatusCode::UNPROCESSABLE_ENTITY, json!({ "invalid": ["name", "email"] }))
    );
}

#[tokio::test]
async fn a_create_with_a_body_that_is_not_json_answers_400() {
    let service: Service = service();
    let reply: Reply = raw(&service.router, Method::POST, "/contacts", &[(KEY, A)], "{name").await;
    assert_eq!(reply.status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn a_create_with_a_body_over_the_limit_answers_413() {
    let service: Service = service();
    let body: String = format!("{{\"name\":\"{}\",\"email\":\"ada@example.com\"}}", "a".repeat(adapter_http::BODY_LIMIT));
    let reply: Reply = raw(&service.router, Method::POST, "/contacts", &[(KEY, A)], &body).await;
    assert_eq!(reply.status, StatusCode::PAYLOAD_TOO_LARGE);
}

#[tokio::test]
async fn the_list_of_no_contacts_is_empty() {
    let service: Service = service();
    let reply: Reply = get(&service.router, "/contacts").await;
    assert_eq!((reply.status, reply.body), (StatusCode::OK, json!([])));
}

#[tokio::test]
async fn the_list_of_one_contact_shows_it() {
    let service: Service = service();
    create_contact(&service.router, A, "Ada", "ada@example.com").await;
    let reply: Reply = get(&service.router, "/contacts").await;
    assert_eq!(
        (reply.status, reply.body),
        (StatusCode::OK, json!([{ "id": A, "version": 1, "name": "Ada", "email": "ada@example.com" }]))
    );
}

#[tokio::test]
async fn the_list_of_many_contacts_shows_each_in_id_order() {
    let service: Service = service();
    create_contact(&service.router, B, "Bea", "bea@example.com").await;
    create_contact(&service.router, A, "Ada", "ada@example.com").await;
    let reply: Reply = get(&service.router, "/contacts").await;
    assert_eq!(
        (reply.status, reply.body),
        (
            StatusCode::OK,
            json!([
                { "id": A, "version": 1, "name": "Ada", "email": "ada@example.com" },
                { "id": B, "version": 1, "name": "Bea", "email": "bea@example.com" }
            ])
        )
    );
}

#[tokio::test]
async fn a_read_answers_200_with_the_version_as_its_etag() {
    let service: Service = service();
    create_contact(&service.router, A, "Ada", "ada@example.com").await;
    let reply: Reply = get(&service.router, &format!("/contacts/{A}")).await;
    assert_eq!(
        (reply.status, reply.headers.get("etag").and_then(|value| value.to_str().ok()), reply.body),
        (
            StatusCode::OK,
            Some("\"1\""),
            json!({ "id": A, "version": 1, "name": "Ada", "email": "ada@example.com" })
        )
    );
}

#[tokio::test]
async fn a_read_of_an_unknown_contact_answers_404() {
    let service: Service = service();
    let reply: Reply = get(&service.router, &format!("/contacts/{A}")).await;
    assert_eq!(reply.status, StatusCode::NOT_FOUND);
}

async fn rename(service: &Service, id: &str, headers: &[(&str, &str)], name: &str) -> Reply {
    send(
        &service.router,
        Method::PATCH,
        &format!("/contacts/{id}"),
        headers,
        Some(json!({ "name": name })),
    )
    .await
}

async fn delete(service: &Service, id: &str, headers: &[(&str, &str)]) -> Reply {
    send(&service.router, Method::DELETE, &format!("/contacts/{id}"), headers, None).await
}

#[tokio::test]
async fn a_rename_at_the_current_etag_answers_200_with_the_next_version() {
    let service: Service = service();
    create_contact(&service.router, A, "Ada", "ada@example.com").await;
    let reply: Reply = rename(&service, A, &[("if-match", "\"1\"")], "Ada Lovelace").await;
    assert_eq!((reply.status, reply.body), (StatusCode::OK, json!({ "version": 2 })));
}

#[tokio::test]
async fn a_rename_is_seen_by_the_next_read() {
    let service: Service = service();
    create_contact(&service.router, A, "Ada", "ada@example.com").await;
    rename(&service, A, &[("if-match", "1")], "Ada Lovelace").await;
    let reply: Reply = get(&service.router, &format!("/contacts/{A}")).await;
    assert_eq!(reply.body, json!({ "id": A, "version": 2, "name": "Ada Lovelace", "email": "ada@example.com" }));
}

#[tokio::test]
async fn a_rename_without_if_match_answers_428() {
    let service: Service = service();
    create_contact(&service.router, A, "Ada", "ada@example.com").await;
    let reply: Reply = rename(&service, A, &[], "Ada Lovelace").await;
    assert_eq!(reply.status, StatusCode::PRECONDITION_REQUIRED);
}

#[tokio::test]
async fn a_rename_at_a_stale_version_answers_412() {
    let service: Service = service();
    create_contact(&service.router, A, "Ada", "ada@example.com").await;
    rename(&service, A, &[("if-match", "1")], "Ada Lovelace").await;
    let reply: Reply = rename(&service, A, &[("if-match", "1")], "Ada King").await;
    assert_eq!(reply.status, StatusCode::PRECONDITION_FAILED);
}

#[tokio::test]
async fn a_rename_whose_if_match_is_not_a_version_answers_400() {
    let service: Service = service();
    create_contact(&service.router, A, "Ada", "ada@example.com").await;
    let reply: Reply = rename(&service, A, &[("if-match", "*")], "Ada Lovelace").await;
    assert_eq!((reply.status, reply.body), (StatusCode::BAD_REQUEST, json!({ "header": "if-match" })));
}

#[tokio::test]
async fn a_rename_of_an_unknown_contact_answers_404() {
    let service: Service = service();
    let reply: Reply = rename(&service, C, &[("if-match", "1")], "Ada Lovelace").await;
    assert_eq!(reply.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_rename_to_an_invalid_name_answers_422_naming_it() {
    let service: Service = service();
    create_contact(&service.router, A, "Ada", "ada@example.com").await;
    let reply: Reply = rename(&service, A, &[("if-match", "1")], "").await;
    assert_eq!((reply.status, reply.body), (StatusCode::UNPROCESSABLE_ENTITY, json!({ "invalid": ["name"] })));
}

#[tokio::test]
async fn a_delete_at_the_current_version_answers_204() {
    let service: Service = service();
    create_contact(&service.router, A, "Ada", "ada@example.com").await;
    let reply: Reply = delete(&service, A, &[("if-match", "1")]).await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn a_deleted_contact_reads_as_404() {
    let service: Service = service();
    create_contact(&service.router, A, "Ada", "ada@example.com").await;
    delete(&service, A, &[("if-match", "1")]).await;
    let reply: Reply = get(&service.router, &format!("/contacts/{A}")).await;
    assert_eq!(reply.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_delete_without_if_match_answers_428() {
    let service: Service = service();
    create_contact(&service.router, A, "Ada", "ada@example.com").await;
    let reply: Reply = delete(&service, A, &[]).await;
    assert_eq!(reply.status, StatusCode::PRECONDITION_REQUIRED);
}

#[tokio::test]
async fn a_delete_at_a_stale_version_answers_412() {
    let service: Service = service();
    create_contact(&service.router, A, "Ada", "ada@example.com").await;
    let reply: Reply = delete(&service, A, &[("if-match", "2")]).await;
    assert_eq!(reply.status, StatusCode::PRECONDITION_FAILED);
}

#[tokio::test]
async fn a_delete_of_an_unknown_contact_answers_404() {
    let service: Service = service();
    let reply: Reply = delete(&service, A, &[("if-match", "1")]).await;
    assert_eq!(reply.status, StatusCode::NOT_FOUND);
}
