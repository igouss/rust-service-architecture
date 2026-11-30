use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use ports::store::{Entry, EntryKind, NewEntry, RawCommit, RawCommitted, Store, StoredState};
use ports::{EntryId, Moment, StoreError, Version};
use rusqlite::{params, Connection, OptionalExtension, Row, Transaction, TransactionBehavior};

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS states (
    lifecycle TEXT NOT NULL,
    stream TEXT NOT NULL,
    version INTEGER NOT NULL,
    state TEXT NOT NULL,
    PRIMARY KEY (lifecycle, stream)
) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS claims (
    space TEXT NOT NULL,
    value TEXT NOT NULL,
    PRIMARY KEY (space, value)
) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS keys (
    key TEXT PRIMARY KEY,
    version INTEGER NOT NULL
) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS entries (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    lifecycle TEXT NOT NULL,
    stream TEXT NOT NULL,
    kind TEXT NOT NULL,
    body TEXT NOT NULL,
    not_before INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS deliveries (
    entry INTEGER NOT NULL,
    consumer TEXT NOT NULL,
    attempts INTEGER NOT NULL DEFAULT 0,
    not_before INTEGER NOT NULL,
    done INTEGER NOT NULL DEFAULT 0,
    parked_cause TEXT,
    PRIMARY KEY (entry, consumer)
) WITHOUT ROWID;
";

const BUSY: Duration = Duration::from_secs(5);

#[derive(Clone)]
pub struct Sqlite {
    connection: Arc<Mutex<Connection>>,
}

pub fn unavailable(error: rusqlite::Error) -> StoreError {
    StoreError::Unavailable { cause: error.to_string() }
}

fn corrupt(what: &str, cause: String) -> StoreError {
    StoreError::Corrupt { what: what.to_string(), cause }
}

fn counted(what: &'static str, value: i64) -> Result<u64, StoreError> {
    u64::try_from(value).map_err(|_negative: std::num::TryFromIntError| corrupt(what, format!("negative integer {value}")))
}

fn version_of(what: &'static str, value: i64) -> Result<Version, StoreError> {
    counted(what, value).map(Version::new)
}

fn stored(what: &str, value: u64) -> Result<i64, StoreError> {
    i64::try_from(value).map_err(|_large: std::num::TryFromIntError| StoreError::Unencodable {
        what: what.to_string(),
        cause: format!("integer {value} exceeds the stored range"),
    })
}

fn kind_name(kind: EntryKind) -> &'static str {
    match kind {
        EntryKind::Event => "event",
        EntryKind::Request => "request",
    }
}

impl Sqlite {
    pub fn open(path: &str) -> Result<Sqlite, StoreError> {
        let connection: Connection = Connection::open(path).map_err(unavailable)?;
        connection.busy_timeout(BUSY).map_err(unavailable)?;
        connection.execute_batch(SCHEMA).map_err(unavailable)?;
        Ok(Sqlite {
            connection: Arc::new(Mutex::new(connection)),
        })
    }

    pub fn install(&self, schema: &str) -> Result<(), StoreError> {
        let guard: MutexGuard<'_, Connection> = self.connection.lock().unwrap_or_else(PoisonError::into_inner);
        guard.execute_batch(schema).map_err(unavailable)
    }

    pub async fn blocking<T: Send + 'static>(&self, work: impl FnOnce(&mut Connection) -> T + Send + 'static) -> Result<T, StoreError> {
        let connection: Arc<Mutex<Connection>> = Arc::clone(&self.connection);
        tokio::task::spawn_blocking(move || {
            let mut guard: MutexGuard<'_, Connection> = connection.lock().unwrap_or_else(PoisonError::into_inner);
            work(&mut guard)
        })
        .await
        .map_err(|error: tokio::task::JoinError| StoreError::Unavailable { cause: error.to_string() })
    }

    pub async fn store<T: Send + 'static>(&self, work: impl FnOnce(&mut Connection) -> Result<T, StoreError> + Send + 'static) -> Result<T, StoreError> {
        self.blocking(work).await?
    }
}

fn immediate(connection: &mut Connection) -> Result<Transaction<'_>, StoreError> {
    connection.transaction_with_behavior(TransactionBehavior::Immediate).map_err(unavailable)
}

fn state_of(connection: &Connection, lifecycle: &str, stream: &str) -> Result<Option<StoredState>, StoreError> {
    let mut statement: rusqlite::CachedStatement<'_> = connection
        .prepare_cached("SELECT stream, version, state FROM states WHERE lifecycle = ?1 AND stream = ?2")
        .map_err(unavailable)?;
    let mut rows: rusqlite::Rows<'_> = statement.query(params![lifecycle, stream]).map_err(unavailable)?;
    match rows.next().map_err(unavailable)? {
        Some(row) => Ok(Some(StoredState {
            version: version_of("states", row.get(1).map_err(unavailable)?)?,
            state: row.get(2).map_err(unavailable)?,
        })),
        None => Ok(None),
    }
}

fn key_version(connection: &Connection, key: &str) -> Result<Option<Version>, StoreError> {
    let found: Option<i64> = connection
        .prepare_cached("SELECT version FROM keys WHERE key = ?1")
        .map_err(unavailable)?
        .query_row(params![key], |row: &Row<'_>| row.get(0))
        .optional()
        .map_err(unavailable)?;
    found.map(|version: i64| version_of("keys", version)).transpose()
}

fn committed(connection: &mut Connection, commit: &RawCommit) -> Result<RawCommitted, StoreError> {
    let transaction: Transaction<'_> = immediate(connection)?;
    let next: Version = commit.read.next();
    let next_stored: i64 = stored(commit.lifecycle, next.get())?;
    if let Some(key) = &commit.key {
        if let Some(version) = key_version(&transaction, key)? {
            return Ok(RawCommitted::Repeated(version));
        }
    }
    let current: Version = state_of(&transaction, commit.lifecycle, &commit.stream)?
        .map(|state: StoredState| state.version)
        .unwrap_or(Version::ZERO);
    if current != commit.read {
        return Ok(RawCommitted::Conflict);
    }
    for (index, (space, value)) in commit.claims.iter().enumerate() {
        let inserted: usize = transaction
            .prepare_cached("INSERT INTO claims (space, value) VALUES (?1, ?2) ON CONFLICT (space, value) DO NOTHING")
            .map_err(unavailable)?
            .execute(params![space, value])
            .map_err(unavailable)?;
        if inserted == 0 {
            return Ok(RawCommitted::Taken(index));
        }
    }
    if let Some(key) = &commit.key {
        transaction
            .prepare_cached("INSERT INTO keys (key, version) VALUES (?1, ?2)")
            .map_err(unavailable)?
            .execute(params![key, next_stored])
            .map_err(unavailable)?;
    }
    transaction
        .prepare_cached(
            "INSERT INTO states (lifecycle, stream, version, state) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (lifecycle, stream) DO UPDATE SET version = excluded.version, state = excluded.state",
        )
        .map_err(unavailable)?
        .execute(params![commit.lifecycle, commit.stream, next_stored, commit.state])
        .map_err(unavailable)?;
    for entry in &commit.entries {
        let NewEntry { kind, body, not_before }: &NewEntry = entry;
        transaction
            .prepare_cached("INSERT INTO entries (lifecycle, stream, kind, body, not_before) VALUES (?1, ?2, ?3, ?4, ?5)")
            .map_err(unavailable)?
            .execute(params![
                commit.lifecycle,
                commit.stream,
                kind_name(*kind),
                body,
                stored("not_before", not_before.0)?
            ])
            .map_err(unavailable)?;
    }
    transaction.commit().map_err(unavailable)?;
    Ok(RawCommitted::Done)
}

fn entry(row: &Row<'_>) -> Result<Entry, StoreError> {
    let attempts: u64 = counted("entries", row.get(3).map_err(unavailable)?)?;
    Ok(Entry {
        id: EntryId::new(counted("entries", row.get(0).map_err(unavailable)?)?),
        stream: row.get(1).map_err(unavailable)?,
        body: row.get(2).map_err(unavailable)?,
        attempts: u32::try_from(attempts).map_err(|_large: std::num::TryFromIntError| corrupt("entries", format!("attempts {attempts} exceed u32")))?,
    })
}

fn claimed(
    connection: &mut Connection,
    consumer: &str,
    lifecycle: &str,
    kind: EntryKind,
    limit: usize,
    now: Moment,
    until: Moment,
) -> Result<Vec<Entry>, StoreError> {
    let limit: i64 = i64::try_from(limit).unwrap_or(i64::MAX);
    let now: i64 = stored("now", now.0)?;
    let until: i64 = stored("until", until.0)?;
    let transaction: Transaction<'_> = immediate(connection)?;
    let mut entries: Vec<Entry> = Vec::new();
    {
        let mut statement: rusqlite::CachedStatement<'_> = transaction
            .prepare_cached(
                "SELECT e.id, e.stream, e.body, COALESCE(d.attempts, 0) + 1 FROM entries e
                 LEFT JOIN deliveries d ON d.entry = e.id AND d.consumer = ?5
                 WHERE e.lifecycle = ?1 AND e.kind = ?2 AND e.not_before <= ?3
                   AND (d.entry IS NULL OR (d.done = 0 AND d.parked_cause IS NULL AND d.not_before <= ?3))
                 ORDER BY e.id LIMIT ?4",
            )
            .map_err(unavailable)?;
        let mut rows: rusqlite::Rows<'_> = statement
            .query(params![lifecycle, kind_name(kind), now, limit, consumer])
            .map_err(unavailable)?;
        while let Some(row) = rows.next().map_err(unavailable)? {
            entries.push(entry(row)?);
        }
    }
    for leased in &entries {
        transaction
            .prepare_cached(
                "INSERT INTO deliveries (entry, consumer, attempts, not_before) VALUES (?1, ?2, 1, ?3)
                 ON CONFLICT (entry, consumer) DO UPDATE SET attempts = attempts + 1, not_before = excluded.not_before",
            )
            .map_err(unavailable)?
            .execute(params![stored("entry", leased.id.get())?, consumer, until])
            .map_err(unavailable)?;
    }
    transaction.commit().map_err(unavailable)?;
    Ok(entries)
}

fn marked(connection: &mut Connection, sql: &'static str, values: impl rusqlite::Params) -> Result<(), StoreError> {
    connection
        .prepare_cached(sql)
        .map_err(unavailable)?
        .execute(values)
        .map(|_changed: usize| ())
        .map_err(unavailable)
}

impl Store for Sqlite {
    async fn load(&self, lifecycle: &'static str, stream: &str) -> Result<Option<StoredState>, StoreError> {
        let stream: String = stream.to_string();
        self.store(move |connection: &mut Connection| state_of(connection, lifecycle, &stream)).await
    }

    async fn repeated(&self, key: &str) -> Result<Option<Version>, StoreError> {
        let key: String = key.to_string();
        self.store(move |connection: &mut Connection| key_version(connection, &key)).await
    }

    async fn commit(&self, commit: RawCommit) -> Result<RawCommitted, StoreError> {
        self.store(move |connection: &mut Connection| committed(connection, &commit)).await
    }

    async fn claim(
        &self,
        consumer: &'static str,
        lifecycle: &'static str,
        kind: EntryKind,
        limit: usize,
        now: Moment,
        until: Moment,
    ) -> Result<Vec<Entry>, StoreError> {
        self.store(move |connection: &mut Connection| claimed(connection, consumer, lifecycle, kind, limit, now, until))
            .await
    }

    async fn done(&self, entry: EntryId, consumer: &'static str) -> Result<(), StoreError> {
        let id: i64 = stored("entry", entry.get())?;
        self.store(move |connection: &mut Connection| {
            marked(
                connection,
                "UPDATE deliveries SET done = 1 WHERE entry = ?1 AND consumer = ?2",
                params![id, consumer],
            )
        })
        .await
    }

    async fn failed(&self, entry: EntryId, consumer: &'static str, again: Moment) -> Result<(), StoreError> {
        let id: i64 = stored("entry", entry.get())?;
        let again: i64 = stored("again", again.0)?;
        self.store(move |connection: &mut Connection| {
            marked(
                connection,
                "UPDATE deliveries SET not_before = ?3 WHERE entry = ?1 AND consumer = ?2",
                params![id, consumer, again],
            )
        })
        .await
    }

    async fn park(&self, entry: EntryId, consumer: &'static str, cause: &str) -> Result<(), StoreError> {
        let id: i64 = stored("entry", entry.get())?;
        let cause: String = cause.to_string();
        self.store(move |connection: &mut Connection| {
            marked(
                connection,
                "UPDATE deliveries SET parked_cause = ?3 WHERE entry = ?1 AND consumer = ?2",
                params![id, consumer, cause],
            )
        })
        .await
    }
}
