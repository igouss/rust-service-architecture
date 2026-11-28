use contacts_domain::{Contact, ContactId};
use contacts_ports::{ContactError, ContactView, Contacts};
use ports::StoreError;
use rusqlite::{ffi, params, Connection, OptionalExtension, Row};
use sqlite_kit::{unavailable, Sqlite};

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS contacts (
    id TEXT PRIMARY KEY,
    email TEXT NOT NULL UNIQUE
) WITHOUT ROWID;
";

pub struct SqliteContacts {
    sqlite: Sqlite,
}

impl SqliteContacts {
    pub fn open(sqlite: Sqlite) -> Result<SqliteContacts, StoreError> {
        sqlite.install(SCHEMA)?;
        Ok(SqliteContacts { sqlite })
    }
}

fn created(connection: &mut Connection, id: &str, email: &str) -> Result<(), ContactError> {
    let inserted: Result<usize, rusqlite::Error> = connection
        .prepare_cached("INSERT INTO contacts (id, email) VALUES (?1, ?2) ON CONFLICT (id) DO NOTHING")
        .map_err(|error: rusqlite::Error| ContactError::Store(unavailable(error)))?
        .execute(params![id, email]);
    match inserted {
        Ok(0) => Err(ContactError::IdTaken),
        Ok(_inserted) => Ok(()),
        Err(rusqlite::Error::SqliteFailure(failure, _message)) if failure.extended_code == ffi::SQLITE_CONSTRAINT_UNIQUE => Err(ContactError::EmailTaken),
        Err(error) => Err(ContactError::Store(unavailable(error))),
    }
}

fn found(connection: &mut Connection, id: &str) -> Result<Option<ContactView>, StoreError> {
    connection
        .prepare_cached("SELECT email FROM contacts WHERE id = ?1")
        .map_err(unavailable)?
        .query_row(params![id], |row: &Row<'_>| row.get(0))
        .optional()
        .map_err(unavailable)
        .map(|email: Option<String>| email.map(|email: String| ContactView { id: ContactId::new(id), email }))
}

impl Contacts for SqliteContacts {
    async fn create_contact(&self, id: &ContactId, contact: &Contact) -> Result<(), ContactError> {
        let id: String = id.as_str().to_string();
        let email: String = contact.email.as_str().to_string();
        self.sqlite
            .blocking(move |connection: &mut Connection| created(connection, &id, &email))
            .await
            .map_err(ContactError::Store)?
    }

    async fn contact(&self, id: &ContactId) -> Result<Option<ContactView>, StoreError> {
        let id: String = id.as_str().to_string();
        self.sqlite.store(move |connection: &mut Connection| found(connection, &id)).await
    }
}
