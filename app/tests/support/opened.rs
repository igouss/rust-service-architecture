use adapter_sqlite::Sqlite;
use ports::StoreError;

pub fn opened() -> Sqlite {
    Sqlite::in_memory().unwrap_or_else(|error: StoreError| panic!("an in-memory database opens: {error:?}"))
}
