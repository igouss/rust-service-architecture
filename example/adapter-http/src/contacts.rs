use app::Application;
use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use domain::contact::{Contact, ContactId, Email};
use ports::{ContactView, Contacts};
use serde::{Deserialize, Serialize};

use crate::ApiError;

#[derive(Deserialize)]
pub struct NewContact {
    email: String,
}

#[derive(Serialize)]
pub struct ContactBody {
    id: String,
    email: String,
}

pub async fn create<K: Contacts>(
    State(application): State<Application<K>>,
    headers: HeaderMap,
    body: Result<Json<NewContact>, JsonRejection>,
) -> Result<StatusCode, ApiError> {
    let id: ContactId = ContactId::new(crate::required_key(&headers)?.as_str());
    let Json(body): Json<NewContact> = body?;
    let email: Email = Email::new(&body.email).ok_or(ApiError::Invalid("email"))?;
    application.create_contact(&id, &Contact { email }).await?;
    Ok(StatusCode::CREATED)
}

pub async fn read<K: Contacts>(State(application): State<Application<K>>, Path(id): Path<String>) -> Result<Json<ContactBody>, ApiError> {
    let view: ContactView = application.contact(&ContactId::new(id)).await?.ok_or(ApiError::NotFound)?;
    Ok(Json(ContactBody {
        id: view.id.as_str().to_string(),
        email: view.email,
    }))
}
