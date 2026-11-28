use domain::contact::{Contact, ContactId};
use ports::{ContactError, ContactView, Contacts, StoreError};

use crate::Application;

impl<K: Contacts> Application<K> {
    pub async fn create_contact(&self, id: &ContactId, contact: &Contact) -> Result<(), ContactError> {
        self.store.create_contact(id, contact).await
    }

    pub async fn contact(&self, id: &ContactId) -> Result<Option<ContactView>, StoreError> {
        self.store.contact(id).await
    }
}
