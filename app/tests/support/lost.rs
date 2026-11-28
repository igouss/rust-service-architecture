use adapter_sqlite::Sqlite;
use ports::store::{Entry, EntryKind, RawCommit, RawCommitted, Store, StoredState};
use ports::{EntryId, Moment, StoreError, Version};

pub const DONE_LOST: &str = "the done write was lost";

pub struct DoneIsLost<'a> {
    pub inner: &'a Sqlite,
}

impl Store for DoneIsLost<'_> {
    async fn load(&self, lifecycle: &'static str, stream: &str) -> Result<Option<StoredState>, StoreError> {
        self.inner.load(lifecycle, stream).await
    }

    async fn states(&self, lifecycle: &'static str) -> Result<Vec<(String, StoredState)>, StoreError> {
        self.inner.states(lifecycle).await
    }

    async fn repeated(&self, key: &str) -> Result<Option<Version>, StoreError> {
        self.inner.repeated(key).await
    }

    async fn commit(&self, commit: RawCommit) -> Result<RawCommitted, StoreError> {
        self.inner.commit(commit).await
    }

    async fn claim(&self, lifecycle: &'static str, kind: EntryKind, limit: usize, now: Moment, until: Moment) -> Result<Vec<Entry>, StoreError> {
        self.inner.claim(lifecycle, kind, limit, now, until).await
    }

    async fn done(&self, _entry: EntryId) -> Result<(), StoreError> {
        Err(StoreError::Unavailable { cause: DONE_LOST.to_string() })
    }

    async fn failed(&self, entry: EntryId, again: Moment) -> Result<(), StoreError> {
        self.inner.failed(entry, again).await
    }

    async fn park(&self, entry: EntryId, cause: &str) -> Result<(), StoreError> {
        self.inner.park(entry, cause).await
    }
}

pub async fn bodies(store: &Sqlite, lifecycle: &'static str, kind: EntryKind) -> Vec<String> {
    let claimed: Vec<Entry> = store
        .claim(lifecycle, kind, 100, Moment::new(1_000_000), Moment::new(1_000_000))
        .await
        .unwrap_or_else(|error: StoreError| panic!("claim of {lifecycle} entries failed: {error:?}"));
    claimed.into_iter().map(|entry: Entry| entry.body).collect()
}
