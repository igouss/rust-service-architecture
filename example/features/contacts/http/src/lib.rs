use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, post};
use axum::{Json, Router};
use contacts_app::UseCase;
use contacts_domain::{Contact, ContactId, Email};
use contacts_ports::{ContactError, ContactView, Contacts};
use http_kit::ApiError;
use serde::{Deserialize, Serialize};

pub fn routes<P: Contacts + 'static>(contacts: UseCase<P>) -> Router {
    Router::new()
        .route("/contacts", post(create::<P>))
        .route("/contacts/{id}", get(read::<P>))
        .with_state(contacts)
}

#[derive(Deserialize)]
pub struct NewContact {
    email: String,
}

#[derive(Serialize)]
pub struct ContactBody {
    id: String,
    email: String,
}

fn refused(error: ContactError) -> ApiError {
    match error {
        ContactError::IdTaken => ApiError::Refused("IdTaken"),
        ContactError::EmailTaken => ApiError::Refused("EmailTaken"),
        ContactError::Store(error) => ApiError::Store(error),
    }
}

async fn create<P: Contacts>(
    State(contacts): State<UseCase<P>>,
    headers: HeaderMap,
    body: Result<Json<NewContact>, JsonRejection>,
) -> Result<StatusCode, ApiError> {
    let id: ContactId = ContactId::new(http_kit::required_key(&headers)?.as_str());
    let Json(body): Json<NewContact> = body?;
    let email: Email = Email::new(&body.email).ok_or(ApiError::Invalid("email"))?;
    contacts.create_contact(&id, &Contact { email }).await.map_err(refused)?;
    Ok(StatusCode::CREATED)
}

async fn read<P: Contacts>(State(contacts): State<UseCase<P>>, Path(id): Path<String>) -> Result<Json<ContactBody>, ApiError> {
    let view: ContactView = contacts.contact(&ContactId::new(id)).await?.ok_or(ApiError::NotFound)?;
    Ok(Json(ContactBody {
        id: view.id.as_str().to_string(),
        email: view.email,
    }))
}
