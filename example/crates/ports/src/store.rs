use std::future::Future;

use crate::{EntryId, Moment, StoreError, Version};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredState {
    pub version: Version,
    pub state: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EntryKind {
    Event,
    Request,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewEntry {
    pub kind: EntryKind,
    pub body: String,
    pub not_before: Moment,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawCommit {
    pub lifecycle: &'static str,
    pub stream: String,
    pub read: Version,
    pub state: String,
    pub entries: Vec<NewEntry>,
    pub claims: Vec<(&'static str, String)>,
    pub key: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RawCommitted {
    Done,
    Repeated(Version),
    Taken(usize),
    Conflict,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub id: EntryId,
    pub stream: String,
    pub body: String,
    pub attempts: u32,
}

pub trait Store: Send + Sync {
    fn load(&self, lifecycle: &'static str, stream: &str) -> impl Future<Output = Result<Option<StoredState>, StoreError>> + Send;
    fn repeated(&self, key: &str) -> impl Future<Output = Result<Option<Version>, StoreError>> + Send;
    fn commit(&self, commit: RawCommit) -> impl Future<Output = Result<RawCommitted, StoreError>> + Send;
    fn claim(
        &self,
        consumer: &'static str,
        lifecycle: &'static str,
        kind: EntryKind,
        limit: usize,
        now: Moment,
        until: Moment,
    ) -> impl Future<Output = Result<Vec<Entry>, StoreError>> + Send;
    fn done(&self, entry: EntryId, consumer: &'static str) -> impl Future<Output = Result<(), StoreError>> + Send;
    fn failed(&self, entry: EntryId, consumer: &'static str, again: Moment) -> impl Future<Output = Result<(), StoreError>> + Send;
    fn park(&self, entry: EntryId, consumer: &'static str, cause: &str) -> impl Future<Output = Result<(), StoreError>> + Send;
}
