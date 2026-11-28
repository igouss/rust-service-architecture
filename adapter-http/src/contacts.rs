use app::Application;
use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, State};
use axum::http::header::ETAG;
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use domain::contact::{Contact, ContactId, Field, Name};
use ports::{ContactView, Contacts, Version};
use serde::{Deserialize, Serialize};

use crate::{ApiError, Versioned};

#[derive(Deserialize)]
pub struct NewContact {
    name: String,
    email: String,
}

#[derive(Deserialize)]
pub struct Rename {
    name: String,
}

#[derive(Serialize)]
pub struct Created {
    id: String,
    version: u64,
}

#[derive(Serialize)]
pub struct ContactBody {
    id: String,
    version: u64,
    name: String,
    email: String,
}

impl From<ContactView> for ContactBody {
    fn from(view: ContactView) -> ContactBody {
        ContactBody {
            id: view.id.as_str().to_string(),
            version: view.version.get(),
            name: view.contact.name.as_str().to_string(),
            email: view.contact.email.as_str().to_string(),
        }
    }
}

fn field(field: Field) -> &'static str {
    match field {
        Field::Name => "name",
        Field::Email => "email",
    }
}

fn invalid(fields: Vec<Field>) -> ApiError {
    ApiError::Invalid(fields.into_iter().map(field).collect())
}

pub async fn create<K: Contacts>(
    State(application): State<Application<K>>,
    headers: HeaderMap,
    body: Result<Json<NewContact>, JsonRejection>,
) -> Result<(StatusCode, Json<Created>), ApiError> {
    let id: ContactId = ContactId::new(crate::required_key(&headers)?);
    let Json(body): Json<NewContact> = body?;
    let contact: Contact = Contact::parse(&body.name, &body.email).map_err(invalid)?;
    let version: Version = application.create_contact(&id, &contact).await?;
    Ok((
        StatusCode::CREATED,
        Json(Created {
            id: id.as_str().to_string(),
            version: version.get(),
        }),
    ))
}

pub async fn list<K: Contacts>(State(application): State<Application<K>>) -> Result<Json<Vec<ContactBody>>, ApiError> {
    let mut views: Vec<ContactView> = application.contacts().await?;
    views.sort_by(|left: &ContactView, right: &ContactView| left.id.cmp(&right.id));
    Ok(Json(views.into_iter().map(ContactBody::from).collect()))
}

pub async fn read<K: Contacts>(
    State(application): State<Application<K>>,
    Path(id): Path<String>,
) -> Result<([(axum::http::HeaderName, String); 1], Json<ContactBody>), ApiError> {
    let view: ContactView = application.contact(&ContactId::new(id)).await?.ok_or(ApiError::NotFound)?;
    Ok(([(ETAG, crate::etag(view.version))], Json(ContactBody::from(view))))
}

pub async fn rename<K: Contacts>(
    State(application): State<Application<K>>,
    Path(id): Path<String>,
    headers: HeaderMap,
    body: Result<Json<Rename>, JsonRejection>,
) -> Result<Json<Versioned>, ApiError> {
    let read: Version = crate::read_version(&headers)?;
    let Json(body): Json<Rename> = body?;
    let name: Name = Name::new(&body.name).ok_or_else(|| invalid(vec![Field::Name]))?;
    let version: Version = application.rename_contact(&ContactId::new(id), read, &name).await?;
    Ok(Json(Versioned { version: version.get() }))
}

pub async fn delete<K: Contacts>(State(application): State<Application<K>>, Path(id): Path<String>, headers: HeaderMap) -> Result<StatusCode, ApiError> {
    let read: Version = crate::read_version(&headers)?;
    application.delete_contact(&ContactId::new(id), read).await?;
    Ok(StatusCode::NO_CONTENT)
}
