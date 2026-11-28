use std::sync::Arc;

use contacts_domain::{Contact, ContactId};
use contacts_ports::{ContactError, ContactView, Contacts};
use ports::StoreError;

pub struct UseCase<P> {
    port: Arc<P>,
}

impl<P> Clone for UseCase<P> {
    fn clone(&self) -> UseCase<P> {
        UseCase { port: Arc::clone(&self.port) }
    }
}

impl<P> UseCase<P> {
    pub fn new(port: P) -> UseCase<P> {
        UseCase { port: Arc::new(port) }
    }
}

impl<P: Contacts> UseCase<P> {
    pub async fn create_contact(&self, id: &ContactId, contact: &Contact) -> Result<(), ContactError> {
        self.port.create_contact(id, contact).await
    }

    pub async fn contact(&self, id: &ContactId) -> Result<Option<ContactView>, StoreError> {
        self.port.contact(id).await
    }
}
