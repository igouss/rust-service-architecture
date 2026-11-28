#![allow(clippy::expect_used)]

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use adapter_sqlite::{Durability, Sqlite};
use ports::store::{RawCommit, RawCommitted, Store, StoredState};
use ports::{StoreError, Version};

static FILES: AtomicU64 = AtomicU64::new(0);

struct Database {
    path: PathBuf,
}

impl Database {
    fn new() -> Database {
        let number: u64 = FILES.fetch_add(1, Ordering::SeqCst);
        let database: Database = Database {
            path: std::env::temp_dir().join(format!("adapter-sqlite-{}-{number}.db", std::process::id())),
        };
        database.remove();
        database
    }

    fn path(&self) -> &str {
        self.path.to_str().expect("a UTF-8 temporary path")
    }

    fn remove(&self) {
        let _main: Result<(), std::io::Error> = std::fs::remove_file(&self.path);
        let _wal: Result<(), std::io::Error> = std::fs::remove_file(format!("{}-wal", self.path()));
        let _shm: Result<(), std::io::Error> = std::fs::remove_file(format!("{}-shm", self.path()));
    }
}

impl Drop for Database {
    fn drop(&mut self) {
        self.remove();
    }
}

fn first_commit() -> RawCommit {
    RawCommit {
        lifecycle: "task",
        stream: "t-1".to_string(),
        read: Version::ZERO,
        state: r#"{"Open":{"title":"t-1"}}"#.to_string(),
        entries: Vec::new(),
        claims: Vec::new(),
        key: None,
    }
}

#[tokio::test]
async fn a_reopened_file_database_loads_the_same_state_and_version() {
    let database: Database = Database::new();
    let first: Sqlite = Sqlite::open(database.path(), Durability::Full).expect("opens");
    assert_eq!(first.commit(first_commit()).await, Ok(RawCommitted::Done));
    drop(first);
    let second: Sqlite = Sqlite::open(database.path(), Durability::Full).expect("reopens");
    assert_eq!(
        second.load("task", "t-1").await,
        Ok(Some(StoredState {
            version: Version::new(1),
            state: r#"{"Open":{"title":"t-1"}}"#.to_string(),
        }))
    );
}

#[tokio::test]
async fn a_state_row_whose_version_is_not_an_integer_loads_as_corrupt() {
    let database: Database = Database::new();
    let store: Sqlite = Sqlite::open(database.path(), Durability::Normal).expect("opens");
    assert_eq!(store.commit(first_commit()).await, Ok(RawCommitted::Done));
    drop(store);
    let raw: rusqlite::Connection = rusqlite::Connection::open(database.path()).expect("raw");
    raw.execute("UPDATE states SET version = 'x'", []).expect("corrupted");
    drop(raw);
    let reopened: Sqlite = Sqlite::open(database.path(), Durability::Normal).expect("reopens");
    let loaded: Result<Option<StoredState>, StoreError> = reopened.load("task", "t-1").await;
    assert!(matches!(loaded, Err(StoreError::Corrupt { .. })));
}
