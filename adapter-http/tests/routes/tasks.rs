use axum::http::StatusCode;
use serde_json::json;

use crate::support::{add_task, complete_task, get, service, Reply, Service, A, B, C, KEY};

#[tokio::test]
async fn an_add_answers_201_with_version_1() {
    let service: Service = service();
    let reply: Reply = add_task(&service.router, A, "Write the report").await;
    assert_eq!((reply.status, reply.body), (StatusCode::CREATED, json!({ "version": 1 })));
}

#[tokio::test]
async fn an_add_repeated_under_the_same_key_answers_the_first_version() {
    let service: Service = service();
    add_task(&service.router, A, "Write the report").await;
    let reply: Reply = add_task(&service.router, A, "Write the report").await;
    assert_eq!((reply.status, reply.body), (StatusCode::CREATED, json!({ "version": 1 })));
}

#[tokio::test]
async fn an_add_repeated_under_the_same_key_adds_one_task() {
    let service: Service = service();
    add_task(&service.router, A, "Write the report").await;
    add_task(&service.router, A, "Write the report").await;
    let reply: Reply = get(&service.router, "/tasks").await;
    assert_eq!(reply.body, json!([{ "id": A, "title": "Write the report", "done": false }]));
}

#[tokio::test]
async fn an_add_with_a_title_already_held_answers_409_title_taken() {
    let service: Service = service();
    add_task(&service.router, A, "Write the report").await;
    let reply: Reply = add_task(&service.router, B, "write the REPORT").await;
    assert_eq!((reply.status, reply.body), (StatusCode::CONFLICT, json!({ "refusal": "TitleTaken" })));
}

#[tokio::test]
async fn an_add_with_a_blank_title_answers_422_naming_it() {
    let service: Service = service();
    let reply: Reply = add_task(&service.router, A, "   ").await;
    assert_eq!((reply.status, reply.body), (StatusCode::UNPROCESSABLE_ENTITY, json!({ "invalid": ["title"] })));
}

#[tokio::test]
async fn an_add_whose_key_is_not_a_uuid_answers_400() {
    let service: Service = service();
    let reply: Reply = add_task(&service.router, "task-1", "Write the report").await;
    assert_eq!((reply.status, reply.body), (StatusCode::BAD_REQUEST, json!({ "header": KEY })));
}

#[tokio::test]
async fn completing_an_open_task_answers_200_with_the_next_version() {
    let service: Service = service();
    add_task(&service.router, A, "Write the report").await;
    let reply: Reply = complete_task(&service.router, A, &[]).await;
    assert_eq!((reply.status, reply.body), (StatusCode::OK, json!({ "version": 2 })));
}

#[tokio::test]
async fn completing_a_done_task_answers_409_already_done() {
    let service: Service = service();
    add_task(&service.router, A, "Write the report").await;
    complete_task(&service.router, A, &[]).await;
    let reply: Reply = complete_task(&service.router, A, &[]).await;
    assert_eq!((reply.status, reply.body), (StatusCode::CONFLICT, json!({ "refusal": "AlreadyDone" })));
}

#[tokio::test]
async fn completing_repeated_under_the_same_key_answers_the_first_version() {
    let service: Service = service();
    add_task(&service.router, A, "Write the report").await;
    complete_task(&service.router, A, &[(KEY, B)]).await;
    let reply: Reply = complete_task(&service.router, A, &[(KEY, B)]).await;
    assert_eq!((reply.status, reply.body), (StatusCode::OK, json!({ "version": 2 })));
}

#[tokio::test]
async fn completing_an_unknown_task_answers_409_not_found() {
    let service: Service = service();
    let reply: Reply = complete_task(&service.router, C, &[]).await;
    assert_eq!((reply.status, reply.body), (StatusCode::CONFLICT, json!({ "refusal": "NotFound" })));
}

#[tokio::test]
async fn completing_under_a_key_that_is_not_a_uuid_answers_400() {
    let service: Service = service();
    add_task(&service.router, A, "Write the report").await;
    let reply: Reply = complete_task(&service.router, A, &[(KEY, "again")]).await;
    assert_eq!((reply.status, reply.body), (StatusCode::BAD_REQUEST, json!({ "header": KEY })));
}

#[tokio::test]
async fn the_list_of_no_tasks_is_empty() {
    let service: Service = service();
    let reply: Reply = get(&service.router, "/tasks").await;
    assert_eq!((reply.status, reply.body), (StatusCode::OK, json!([])));
}

#[tokio::test]
async fn the_list_of_one_task_shows_it_open() {
    let service: Service = service();
    add_task(&service.router, A, "Write the report").await;
    let reply: Reply = get(&service.router, "/tasks").await;
    assert_eq!(
        (reply.status, reply.body),
        (StatusCode::OK, json!([{ "id": A, "title": "Write the report", "done": false }]))
    );
}

#[tokio::test]
async fn the_list_of_many_tasks_shows_each_in_id_order_with_its_done_flag() {
    let service: Service = service();
    add_task(&service.router, B, "Send the report").await;
    add_task(&service.router, A, "Write the report").await;
    complete_task(&service.router, A, &[]).await;
    let reply: Reply = get(&service.router, "/tasks").await;
    assert_eq!(
        (reply.status, reply.body),
        (
            StatusCode::OK,
            json!([
                { "id": A, "title": "Write the report", "done": true },
                { "id": B, "title": "Send the report", "done": false }
            ])
        )
    );
}
