use adapter_sqlite::Sqlite;
use ports::store::{Entry, EntryKind, RawCommit, RawCommitted, Store, StoredState};
use ports::{EntryId, Moment, StoreError, Version};

pub struct AlwaysConflicts<'a> {
    pub inner: &'a Sqlite,
}

impl Store for AlwaysConflicts<'_> {
    async fn load(&self, lifecycle: &'static str, stream: &str) -> Result<Option<StoredState>, StoreError> {
        self.inner.load(lifecycle, stream).await
    }

    async fn states(&self, lifecycle: &'static str) -> Result<Vec<(String, StoredState)>, StoreError> {
        self.inner.states(lifecycle).await
    }

    async fn repeated(&self, key: &str) -> Result<Option<Version>, StoreError> {
        self.inner.repeated(key).await
    }

    async fn commit(&self, _commit: RawCommit) -> Result<RawCommitted, StoreError> {
        Ok(RawCommitted::Conflict)
    }

    async fn claim(&self, lifecycle: &'static str, kind: EntryKind, limit: usize, now: Moment, until: Moment) -> Result<Vec<Entry>, StoreError> {
        self.inner.claim(lifecycle, kind, limit, now, until).await
    }

    async fn done(&self, entry: EntryId) -> Result<(), StoreError> {
        self.inner.done(entry).await
    }

    async fn failed(&self, entry: EntryId, again: Moment) -> Result<(), StoreError> {
        self.inner.failed(entry, again).await
    }

    async fn park(&self, entry: EntryId, cause: &str) -> Result<(), StoreError> {
        self.inner.park(entry, cause).await
    }
}
