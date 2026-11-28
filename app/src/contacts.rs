use domain::contact::{Contact, ContactId, Name};
use ports::{ContactError, ContactView, Contacts, StoreError, Version};

use crate::Application;

impl<K: Contacts> Application<K> {
    pub async fn create_contact(&self, id: &ContactId, contact: &Contact) -> Result<Version, ContactError> {
        self.store.create_contact(id, contact).await
    }

    pub async fn rename_contact(&self, id: &ContactId, read: Version, name: &Name) -> Result<Version, ContactError> {
        self.store.rename_contact(id, read, name).await
    }

    pub async fn delete_contact(&self, id: &ContactId, read: Version) -> Result<(), ContactError> {
        self.store.delete_contact(id, read).await
    }

    pub async fn contact(&self, id: &ContactId) -> Result<Option<ContactView>, StoreError> {
        self.store.contact(id).await
    }

    pub async fn contacts(&self) -> Result<Vec<ContactView>, StoreError> {
        self.store.contacts().await
    }
}
