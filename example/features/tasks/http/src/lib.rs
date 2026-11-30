use app::{Answer, Key, Loaded};
use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, post};
use axum::{Json, Router};
use domain::Id;
use http_kit::{ApiError, Versioned};
use ports::store::Store;
use serde::{Deserialize, Serialize};
use tasks_app::UseCase;
use tasks_domain::{AddTask, Task, TaskRefusal, Title};

pub fn routes<K: Store + 'static>(tasks: UseCase<K>) -> Router {
    Router::new()
        .route("/tasks", post(add::<K>))
        .route("/tasks/{id}", get(read::<K>))
        .route("/tasks/{id}/complete", post(complete::<K>))
        .with_state(tasks)
}

#[derive(Deserialize)]
pub struct NewTask {
    title: String,
}

#[derive(Serialize)]
pub struct TaskBody {
    title: String,
    done: bool,
}

fn refusal(refusal: TaskRefusal) -> &'static str {
    match refusal {
        TaskRefusal::AlreadyExists => "AlreadyExists",
        TaskRefusal::TitleTaken => "TitleTaken",
        TaskRefusal::NotFound => "NotFound",
        TaskRefusal::AlreadyDone => "AlreadyDone",
    }
}

async fn add<K: Store>(
    State(tasks): State<UseCase<K>>,
    headers: HeaderMap,
    body: Result<Json<NewTask>, JsonRejection>,
) -> Result<(StatusCode, Json<Versioned>), ApiError> {
    let key: Key = http_kit::required_key(&headers)?;
    let Json(body): Json<NewTask> = body?;
    let title: Title = Title::new(&body.title).ok_or(ApiError::Invalid(vec!["title"]))?;
    let answer: Answer<TaskRefusal> = tasks.add_task(&Id::new(key.as_str()), AddTask { title }, &key).await?;
    Ok((StatusCode::CREATED, http_kit::accepted(answer, refusal)?))
}

async fn complete<K: Store>(State(tasks): State<UseCase<K>>, Path(id): Path<String>, headers: HeaderMap) -> Result<Json<Versioned>, ApiError> {
    let answer: Answer<TaskRefusal> = tasks.complete_task(&Id::new(id), http_kit::key(&headers).as_ref()).await?;
    http_kit::accepted(answer, refusal)
}

async fn read<K: Store>(State(tasks): State<UseCase<K>>, Path(id): Path<String>) -> Result<Json<TaskBody>, ApiError> {
    let loaded: Loaded<Task> = tasks.task(&Id::new(id)).await?;
    match loaded.state() {
        Task::Absent => Err(ApiError::NotFound),
        Task::Open { title } => Ok(Json(TaskBody {
            title: title.as_str().to_string(),
            done: false,
        })),
        Task::Done { title } => Ok(Json(TaskBody {
            title: title.as_str().to_string(),
            done: true,
        })),
    }
}
