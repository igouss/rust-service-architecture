use domain::contact::{Contact, ContactId, Name};

use crate::{ContactError, ContactView, Contacts, Version};

fn person(name: &str, email: &str) -> Contact {
    Contact::parse(name, email).unwrap_or_else(|fields: Vec<domain::contact::Field>| panic!("conformance fixture {name} <{email}> is invalid: {fields:?}"))
}

fn name(text: &str) -> Name {
    Name::new(text).unwrap_or_else(|| panic!("conformance fixture name {text:?} is invalid"))
}

fn view(id: &str, version: u64, contact: Contact) -> ContactView {
    ContactView {
        id: ContactId::new(id),
        version: Version::new(version),
        contact,
    }
}

/// When a contact is created under a free id and email, `contact` shall return it at version 1.
pub async fn contact_created_is_read_at_version_one<K: Contacts>(contacts: K) {
    assert_eq!(
        contacts.create_contact(&ContactId::new("a"), &person("Ann", "ann@x.org")).await,
        Ok(Version::new(1))
    );
    assert_eq!(contacts.contact(&ContactId::new("a")).await, Ok(Some(view("a", 1, person("Ann", "ann@x.org")))));
}

/// If a contact is created under an id that exists, then the port shall answer `IdTaken` and keep the existing contact.
pub async fn contact_create_under_existing_id_is_id_taken<K: Contacts>(contacts: K) {
    assert_eq!(
        contacts.create_contact(&ContactId::new("a"), &person("Ann", "ann@x.org")).await,
        Ok(Version::new(1))
    );
    assert_eq!(
        contacts.create_contact(&ContactId::new("a"), &person("Bob", "bob@x.org")).await,
        Err(ContactError::IdTaken)
    );
    assert_eq!(contacts.contact(&ContactId::new("a")).await, Ok(Some(view("a", 1, person("Ann", "ann@x.org")))));
}

/// If a contact is created with an email another contact holds, then the port shall answer `EmailTaken` and create nothing.
pub async fn contact_create_with_held_email_is_email_taken<K: Contacts>(contacts: K) {
    assert_eq!(
        contacts.create_contact(&ContactId::new("a"), &person("Ann", "ann@x.org")).await,
        Ok(Version::new(1))
    );
    assert_eq!(
        contacts.create_contact(&ContactId::new("b"), &person("Bob", "ann@x.org")).await,
        Err(ContactError::EmailTaken)
    );
    assert_eq!(contacts.contact(&ContactId::new("b")).await, Ok(None));
}

/// When a contact is renamed at its current version, the port shall answer the next version and `contact` shall return the new name.
pub async fn contact_renamed_at_current_version_has_next_version<K: Contacts>(contacts: K) {
    assert_eq!(
        contacts.create_contact(&ContactId::new("a"), &person("Ann", "ann@x.org")).await,
        Ok(Version::new(1))
    );
    assert_eq!(
        contacts.rename_contact(&ContactId::new("a"), Version::new(1), &name("Anna")).await,
        Ok(Version::new(2))
    );
    assert_eq!(
        contacts.contact(&ContactId::new("a")).await,
        Ok(Some(view("a", 2, person("Anna", "ann@x.org"))))
    );
}

/// If a contact is renamed at a version that is not its current one, then the port shall answer `Conflict` and keep the contact.
pub async fn contact_renamed_at_stale_version_is_conflict<K: Contacts>(contacts: K) {
    assert_eq!(
        contacts.create_contact(&ContactId::new("a"), &person("Ann", "ann@x.org")).await,
        Ok(Version::new(1))
    );
    assert_eq!(
        contacts.rename_contact(&ContactId::new("a"), Version::ZERO, &name("Anna")).await,
        Err(ContactError::Conflict)
    );
    assert_eq!(contacts.contact(&ContactId::new("a")).await, Ok(Some(view("a", 1, person("Ann", "ann@x.org")))));
}

/// If an absent contact is renamed, then the port shall answer `NotFound`.
pub async fn contact_rename_of_absent_is_not_found<K: Contacts>(contacts: K) {
    assert_eq!(
        contacts.rename_contact(&ContactId::new("a"), Version::new(1), &name("Anna")).await,
        Err(ContactError::NotFound)
    );
}

/// If an absent contact is deleted, then the port shall answer `NotFound`.
pub async fn contact_delete_of_absent_is_not_found<K: Contacts>(contacts: K) {
    assert_eq!(
        contacts.delete_contact(&ContactId::new("a"), Version::new(1)).await,
        Err(ContactError::NotFound)
    );
}

/// If a contact is deleted at a version that is not its current one, then the port shall answer `Conflict` and keep the contact.
pub async fn contact_deleted_at_stale_version_is_conflict<K: Contacts>(contacts: K) {
    assert_eq!(
        contacts.create_contact(&ContactId::new("a"), &person("Ann", "ann@x.org")).await,
        Ok(Version::new(1))
    );
    assert_eq!(contacts.delete_contact(&ContactId::new("a"), Version::ZERO).await, Err(ContactError::Conflict));
    assert_eq!(contacts.contact(&ContactId::new("a")).await, Ok(Some(view("a", 1, person("Ann", "ann@x.org")))));
}

/// When a contact is deleted at its current version, `contact` shall return `None`.
pub async fn contact_deleted_is_none<K: Contacts>(contacts: K) {
    assert_eq!(
        contacts.create_contact(&ContactId::new("a"), &person("Ann", "ann@x.org")).await,
        Ok(Version::new(1))
    );
    assert_eq!(contacts.delete_contact(&ContactId::new("a"), Version::new(1)).await, Ok(()));
    assert_eq!(contacts.contact(&ContactId::new("a")).await, Ok(None));
}

/// When a contact is deleted, its email shall be free for another contact.
pub async fn contact_deleted_frees_its_email<K: Contacts>(contacts: K) {
    assert_eq!(
        contacts.create_contact(&ContactId::new("a"), &person("Ann", "ann@x.org")).await,
        Ok(Version::new(1))
    );
    assert_eq!(contacts.delete_contact(&ContactId::new("a"), Version::new(1)).await, Ok(()));
    assert_eq!(
        contacts.create_contact(&ContactId::new("b"), &person("Bob", "ann@x.org")).await,
        Ok(Version::new(1))
    );
}

/// When no contact exists, `contacts` shall return nothing.
pub async fn contacts_of_none_are_empty<K: Contacts>(contacts: K) {
    assert_eq!(contacts.contacts().await, Ok(vec![]));
}

/// When one contact exists, `contacts` shall return it.
pub async fn contacts_of_one<K: Contacts>(contacts: K) {
    assert_eq!(
        contacts.create_contact(&ContactId::new("a"), &person("Ann", "ann@x.org")).await,
        Ok(Version::new(1))
    );
    assert_eq!(contacts.contacts().await, Ok(vec![view("a", 1, person("Ann", "ann@x.org"))]));
}

/// When several contacts exist, `contacts` shall return each of them, ordered by id.
pub async fn contacts_of_many_are_ordered_by_id<K: Contacts>(contacts: K) {
    assert_eq!(
        contacts.create_contact(&ContactId::new("b"), &person("Bob", "bob@x.org")).await,
        Ok(Version::new(1))
    );
    assert_eq!(
        contacts.create_contact(&ContactId::new("a"), &person("Ann", "ann@x.org")).await,
        Ok(Version::new(1))
    );
    assert_eq!(
        contacts.contacts().await,
        Ok(vec![view("a", 1, person("Ann", "ann@x.org")), view("b", 1, person("Bob", "bob@x.org"))])
    );
}
