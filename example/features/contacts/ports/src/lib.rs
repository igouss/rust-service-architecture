use std::future::Future;

use contacts_domain::{Contact, ContactId};
use ports::StoreError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContactView {
    pub id: ContactId,
    pub email: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContactError {
    IdTaken,
    EmailTaken,
    Store(StoreError),
}

pub trait Contacts: Send + Sync {
    fn create_contact(&self, id: &ContactId, contact: &Contact) -> impl Future<Output = Result<(), ContactError>> + Send;
    fn contact(&self, id: &ContactId) -> impl Future<Output = Result<Option<ContactView>, StoreError>> + Send;
}
