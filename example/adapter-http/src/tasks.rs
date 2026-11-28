use app::{Answer, Application, Key, Loaded};
use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use domain::task::{AddTask, CompleteTask, Task, TaskRefusal, Title};
use domain::Id;
use ports::store::Store;
use serde::{Deserialize, Serialize};

use crate::{ApiError, Refusal, Versioned};

#[derive(Deserialize)]
pub struct NewTask {
    title: String,
}

#[derive(Serialize)]
pub struct TaskBody {
    title: String,
    done: bool,
}

impl Refusal for TaskRefusal {
    fn name(self) -> &'static str {
        match self {
            TaskRefusal::AlreadyExists => "AlreadyExists",
            TaskRefusal::TitleTaken => "TitleTaken",
            TaskRefusal::NotFound => "NotFound",
            TaskRefusal::AlreadyDone => "AlreadyDone",
        }
    }
}

pub async fn add<K: Store>(
    State(application): State<Application<K>>,
    headers: HeaderMap,
    body: Result<Json<NewTask>, JsonRejection>,
) -> Result<(StatusCode, Json<Versioned>), ApiError> {
    let key: Key = crate::required_key(&headers)?;
    let Json(body): Json<NewTask> = body?;
    let title: Title = Title::new(&body.title).ok_or(ApiError::Invalid("title"))?;
    let answer: Answer<TaskRefusal> = application.handle(&Id::new(key.as_str()), AddTask { title }, Some(&key)).await?;
    Ok((StatusCode::CREATED, crate::accepted(answer)?))
}

pub async fn complete<K: Store>(State(application): State<Application<K>>, Path(id): Path<String>, headers: HeaderMap) -> Result<Json<Versioned>, ApiError> {
    let answer: Answer<TaskRefusal> = application.handle(&Id::new(id), CompleteTask, crate::key(&headers).as_ref()).await?;
    crate::accepted(answer)
}

pub async fn read<K: Store>(State(application): State<Application<K>>, Path(id): Path<String>) -> Result<Json<TaskBody>, ApiError> {
    let loaded: Loaded<Task> = application.task(&Id::new(id)).await?;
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
