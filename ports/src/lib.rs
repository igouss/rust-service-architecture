use std::future::Future;

use domain::contact::{Contact, ContactId, Name};
use domain::{Claim, Command, Id, Lifecycle, StepOf};
use serde::de::DeserializeOwned;
use serde::Serialize;

#[cfg(feature = "test-util")]
pub mod conformance;
pub mod store;

use store::{EntryKind, NewEntry, RawCommit, RawCommitted, Store, StoredState};

macro_rules! ordinal {
    ($name:ident) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(u64);

        impl $name {
            pub const ZERO: $name = $name(0);

            pub fn new(value: u64) -> $name {
                $name(value)
            }

            pub fn get(self) -> u64 {
                self.0
            }

            pub fn next(self) -> $name {
                $name(self.0.saturating_add(1))
            }
        }
    };
}

ordinal!(Version);
ordinal!(EntryId);
ordinal!(Moment);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoreError {
    Unavailable { cause: String },
    Corrupt { what: String, cause: String },
    Unencodable { what: String, cause: String },
    Contended { lifecycle: &'static str, attempts: u32 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContactView {
    pub id: ContactId,
    pub version: Version,
    pub contact: Contact,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContactError {
    NotFound,
    Conflict,
    IdTaken,
    EmailTaken,
    Store(StoreError),
}

pub trait Contacts: Send + Sync {
    fn create_contact(&self, id: &ContactId, contact: &Contact) -> impl Future<Output = Result<Version, ContactError>> + Send;
    fn rename_contact(&self, id: &ContactId, read: Version, name: &Name) -> impl Future<Output = Result<Version, ContactError>> + Send;
    fn delete_contact(&self, id: &ContactId, read: Version) -> impl Future<Output = Result<(), ContactError>> + Send;
    fn contact(&self, id: &ContactId) -> impl Future<Output = Result<Option<ContactView>, StoreError>> + Send;
    fn contacts(&self) -> impl Future<Output = Result<Vec<ContactView>, StoreError>> + Send;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GatewayError {
    Unavailable { cause: String },
    Rejected { cause: String },
}

pub trait Gateway<R>: Send + Sync {
    type Reply: Send;
    fn perform(&self, entry: EntryId, stream: &str, request: &R) -> impl Future<Output = Result<Self::Reply, GatewayError>> + Send;
}

pub trait Consumer<S: Lifecycle>: Send + Sync {
    fn consume(&self, entry: EntryId, stream: &Id<S>, event: &S::Event) -> impl Future<Output = Result<(), StoreError>> + Send;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Key(String);

impl Key {
    pub fn new(text: impl Into<String>) -> Key {
        Key(text.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn of(entry: EntryId) -> Key {
        Key(format!("entry-{}", entry.get()))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Loaded<S> {
    version: Version,
    state: S,
}

impl<S> Loaded<S> {
    pub fn version(&self) -> Version {
        self.version
    }

    pub fn state(&self) -> &S {
        &self.state
    }
}

#[must_use = "a transition that is never committed loses its decision"]
pub struct Transition<S: Lifecycle> {
    read: Version,
    state: S,
    step: StepOf<S>,
}

impl<S: Lifecycle> Transition<S> {
    pub fn state(&self) -> &S {
        &self.state
    }
}

pub fn decide<C: Command>(command: C, loaded: Loaded<C::Reads>) -> Result<Transition<C::Reads>, <C::Reads as Lifecycle>::Refusal> {
    let step: StepOf<C::Reads> = command.decide(&loaded.state)?;
    let state: C::Reads = step.events.iter().fold(loaded.state, C::Reads::evolve);
    Ok(Transition {
        read: loaded.version,
        state,
        step,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Committed<J> {
    Accepted(Version),
    Repeated(Version),
    Taken(J),
    Conflict,
}

pub async fn load<S: Lifecycle, K: Store>(store: &K, id: &Id<S>) -> Result<Loaded<S>, StoreError> {
    match store.load(S::NAME, id.as_str()).await? {
        Some(stored) => Ok(Loaded {
            version: stored.version,
            state: decoded(S::NAME, &stored.state)?,
        }),
        None => Ok(Loaded {
            version: Version::ZERO,
            state: S::initial(),
        }),
    }
}

pub async fn states<S: Lifecycle, K: Store>(store: &K) -> Result<Vec<(Id<S>, Loaded<S>)>, StoreError> {
    let stored: Vec<(String, StoredState)> = store.states(S::NAME).await?;
    stored
        .into_iter()
        .map(|(stream, stored): (String, StoredState)| {
            let state: S = decoded(S::NAME, &stored.state)?;
            Ok((
                Id::new(stream),
                Loaded {
                    version: stored.version,
                    state,
                },
            ))
        })
        .collect()
}

pub async fn repeated<S: Lifecycle, K: Store>(store: &K, id: &Id<S>, key: &Key) -> Result<Option<Version>, StoreError> {
    store.repeated(&scoped::<S>(id, key)).await
}

fn scoped<S: Lifecycle>(id: &Id<S>, key: &Key) -> String {
    format!("{}/{}/{}", S::NAME, id.as_str(), key.as_str())
}

pub async fn commit<S: Lifecycle, K: Store>(store: &K, id: &Id<S>, transition: Transition<S>, key: Option<&Key>) -> Result<Committed<S::Refusal>, StoreError> {
    let Transition { read, state, step } = transition;
    let mut entries: Vec<NewEntry> = Vec::with_capacity(step.events.len() + step.requests.len());
    for event in &step.events {
        entries.push(NewEntry {
            kind: EntryKind::Event,
            body: encoded(S::NAME, event)?,
        });
    }
    for request in &step.requests {
        entries.push(NewEntry {
            kind: EntryKind::Request,
            body: encoded(S::NAME, request)?,
        });
    }
    let mut claims: Vec<Claim<S::Refusal>> = step.claims;
    let raw: RawCommit = RawCommit {
        lifecycle: S::NAME,
        stream: id.as_str().to_string(),
        read,
        state: encoded(S::NAME, &state)?,
        entries,
        claims: claims.iter().map(|claim: &Claim<S::Refusal>| (claim.space, claim.value.clone())).collect(),
        key: key.map(|key: &Key| scoped::<S>(id, key)),
    };
    match store.commit(raw).await? {
        RawCommitted::Done => Ok(Committed::Accepted(read.next())),
        RawCommitted::Repeated(version) => Ok(Committed::Repeated(version)),
        RawCommitted::Conflict => Ok(Committed::Conflict),
        RawCommitted::Taken(index) if index < claims.len() => Ok(Committed::Taken(claims.swap_remove(index).taken)),
        RawCommitted::Taken(index) => Err(StoreError::Corrupt {
            what: S::NAME.to_string(),
            cause: format!("the store named claim {index} of {}", claims.len()),
        }),
    }
}

pub fn encoded<T: Serialize>(what: &str, value: &T) -> Result<String, StoreError> {
    serde_json::to_string(value).map_err(|error: serde_json::Error| StoreError::Unencodable {
        what: what.to_string(),
        cause: error.to_string(),
    })
}

pub fn decoded<T: DeserializeOwned>(what: &str, text: &str) -> Result<T, StoreError> {
    serde_json::from_str(text).map_err(|error: serde_json::Error| StoreError::Corrupt {
        what: what.to_string(),
        cause: error.to_string(),
    })
}
