use std::sync::Arc;

use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use domain::task::{AddTask, CompleteTask, Task, TaskRefusal, Title};
use domain::Id;
use ports::store::Store;
use ports::{Key, Loaded};
use serde::{Deserialize, Serialize};

use crate::{ApiError, Refusal, Versioned};

#[derive(Deserialize)]
pub struct NewTask {
    title: String,
}

#[derive(Serialize)]
pub struct TaskBody {
    id: String,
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
    State(store): State<Arc<K>>,
    headers: HeaderMap,
    body: Result<Json<NewTask>, JsonRejection>,
) -> Result<(StatusCode, Json<Versioned>), ApiError> {
    let key: String = crate::required_key(&headers)?;
    let Json(body): Json<NewTask> = body?;
    let title: Title = Title::new(&body.title).ok_or(ApiError::Invalid(vec!["title"]))?;
    let id: Id<Task> = Id::new(key.as_str());
    let answer: app::Answer<TaskRefusal> = app::handle(store.as_ref(), &id, AddTask { title }, Some(&Key::new(key))).await?;
    Ok((StatusCode::CREATED, Json(crate::accepted(answer)?)))
}

pub async fn complete<K: Store>(State(store): State<Arc<K>>, Path(id): Path<String>, headers: HeaderMap) -> Result<Json<Versioned>, ApiError> {
    let key: Option<Key> = crate::key(&headers)?.map(Key::new);
    let answer: app::Answer<TaskRefusal> = app::handle(store.as_ref(), &Id::new(id), CompleteTask, key.as_ref()).await?;
    Ok(Json(crate::accepted(answer)?))
}

pub async fn list<K: Store>(State(store): State<Arc<K>>) -> Result<Json<Vec<TaskBody>>, ApiError> {
    let mut tasks: Vec<TaskBody> = ports::states::<Task, K>(store.as_ref()).await?.into_iter().filter_map(listed).collect();
    tasks.sort_by(|left: &TaskBody, right: &TaskBody| left.id.cmp(&right.id));
    Ok(Json(tasks))
}

fn listed((id, loaded): (Id<Task>, Loaded<Task>)) -> Option<TaskBody> {
    let body = |title: &Title, done: bool| TaskBody {
        id: id.as_str().to_string(),
        title: title.as_str().to_string(),
        done,
    };
    match loaded.state() {
        Task::Absent => None,
        Task::Open { title } => Some(body(title, false)),
        Task::Done { title } => Some(body(title, true)),
    }
}
