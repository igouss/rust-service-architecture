use domain::contact::{Contact, ContactId, Email, Name};
use ports::{ContactError, ContactView, Contacts, StoreError, Version};
use rusqlite::{ffi, params, Connection, OptionalExtension, Row, Transaction};

use super::{corrupt, immediate, read_fault, stored, unavailable, version_of, Sqlite};

fn contact_view(row: &Row<'_>) -> Result<ContactView, StoreError> {
    let fault = read_fault("contacts");
    let id: String = row.get(0).map_err(&fault)?;
    let name: String = row.get(2).map_err(&fault)?;
    let email: String = row.get(3).map_err(&fault)?;
    Ok(ContactView {
        id: ContactId::new(id),
        version: version_of("contacts", row.get(1).map_err(&fault)?)?,
        contact: Contact {
            name: Name::try_from(name).map_err(|name: String| corrupt("contacts", format!("invalid name {name:?}")))?,
            email: Email::try_from(email).map_err(|email: String| corrupt("contacts", format!("invalid email {email:?}")))?,
        },
    })
}

fn contact_versions(transaction: &Transaction<'_>, id: &str) -> Result<Option<Version>, StoreError> {
    let found: Option<i64> = transaction
        .prepare_cached("SELECT version FROM contacts WHERE id = ?1")
        .map_err(unavailable)?
        .query_row(params![id], |row: &Row<'_>| row.get(0))
        .optional()
        .map_err(read_fault("contacts"))?;
    found.map(|version: i64| version_of("contacts", version)).transpose()
}

fn unchanged(transaction: &Transaction<'_>, id: &str) -> ContactError {
    match contact_versions(transaction, id) {
        Ok(Some(_version)) => ContactError::Conflict,
        Ok(None) => ContactError::NotFound,
        Err(error) => ContactError::Store(error),
    }
}

fn created(connection: &mut Connection, id: &str, contact: &Contact) -> Result<Version, ContactError> {
    let version: Version = Version::ZERO.next();
    let stored_version: i64 = stored("contacts", version.get()).map_err(ContactError::Store)?;
    let inserted: Result<usize, rusqlite::Error> = connection
        .prepare_cached("INSERT INTO contacts (id, version, name, email) VALUES (?1, ?2, ?3, ?4) ON CONFLICT (id) DO NOTHING")
        .map_err(|error: rusqlite::Error| ContactError::Store(unavailable(error)))?
        .execute(params![id, stored_version, contact.name.as_str(), contact.email.as_str()]);
    match inserted {
        Ok(0) => Err(ContactError::IdTaken),
        Ok(_inserted) => Ok(version),
        Err(rusqlite::Error::SqliteFailure(failure, _message)) if failure.extended_code == ffi::SQLITE_CONSTRAINT_UNIQUE => Err(ContactError::EmailTaken),
        Err(error) => Err(ContactError::Store(unavailable(error))),
    }
}

fn renamed(connection: &mut Connection, id: &str, read: Version, name: &str) -> Result<Version, ContactError> {
    let next: i64 = stored("contacts", read.next().get()).map_err(ContactError::Store)?;
    let read_stored: i64 = stored("contacts", read.get()).map_err(ContactError::Store)?;
    let transaction: Transaction<'_> = immediate(connection).map_err(ContactError::Store)?;
    let changed: usize = transaction
        .prepare_cached("UPDATE contacts SET name = ?3, version = ?4 WHERE id = ?1 AND version = ?2")
        .map_err(|error: rusqlite::Error| ContactError::Store(unavailable(error)))?
        .execute(params![id, read_stored, name, next])
        .map_err(|error: rusqlite::Error| ContactError::Store(unavailable(error)))?;
    if changed == 0 {
        return Err(unchanged(&transaction, id));
    }
    transaction.commit().map_err(|error: rusqlite::Error| ContactError::Store(unavailable(error)))?;
    Ok(read.next())
}

fn deleted(connection: &mut Connection, id: &str, read: Version) -> Result<(), ContactError> {
    let read_stored: i64 = stored("contacts", read.get()).map_err(ContactError::Store)?;
    let transaction: Transaction<'_> = immediate(connection).map_err(ContactError::Store)?;
    let changed: usize = transaction
        .prepare_cached("DELETE FROM contacts WHERE id = ?1 AND version = ?2")
        .map_err(|error: rusqlite::Error| ContactError::Store(unavailable(error)))?
        .execute(params![id, read_stored])
        .map_err(|error: rusqlite::Error| ContactError::Store(unavailable(error)))?;
    if changed == 0 {
        return Err(unchanged(&transaction, id));
    }
    transaction.commit().map_err(|error: rusqlite::Error| ContactError::Store(unavailable(error)))
}

impl Contacts for Sqlite {
    async fn create_contact(&self, id: &ContactId, contact: &Contact) -> Result<Version, ContactError> {
        let id: String = id.as_str().to_string();
        let contact: Contact = contact.clone();
        self.contacts_write(move |connection: &mut Connection| created(connection, &id, &contact)).await
    }

    async fn rename_contact(&self, id: &ContactId, read: Version, name: &Name) -> Result<Version, ContactError> {
        let id: String = id.as_str().to_string();
        let name: String = name.as_str().to_string();
        self.contacts_write(move |connection: &mut Connection| renamed(connection, &id, read, &name))
            .await
    }

    async fn delete_contact(&self, id: &ContactId, read: Version) -> Result<(), ContactError> {
        let id: String = id.as_str().to_string();
        self.contacts_write(move |connection: &mut Connection| deleted(connection, &id, read)).await
    }

    async fn contact(&self, id: &ContactId) -> Result<Option<ContactView>, StoreError> {
        let id: String = id.as_str().to_string();
        self.store(move |connection: &mut Connection| {
            let mut statement: rusqlite::CachedStatement<'_> = connection
                .prepare_cached("SELECT id, version, name, email FROM contacts WHERE id = ?1")
                .map_err(unavailable)?;
            let mut rows: rusqlite::Rows<'_> = statement.query(params![id]).map_err(unavailable)?;
            match rows.next().map_err(unavailable)? {
                Some(row) => contact_view(row).map(Some),
                None => Ok(None),
            }
        })
        .await
    }

    async fn contacts(&self) -> Result<Vec<ContactView>, StoreError> {
        self.store(move |connection: &mut Connection| {
            let mut statement: rusqlite::CachedStatement<'_> = connection
                .prepare_cached("SELECT id, version, name, email FROM contacts ORDER BY id")
                .map_err(unavailable)?;
            let mut rows: rusqlite::Rows<'_> = statement.query([]).map_err(unavailable)?;
            let mut views: Vec<ContactView> = Vec::new();
            while let Some(row) = rows.next().map_err(unavailable)? {
                views.push(contact_view(row)?);
            }
            Ok(views)
        })
        .await
    }
}
