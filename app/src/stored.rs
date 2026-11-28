use domain::{Claim, Id, Lifecycle, StepOf};
use ports::store::{EntryKind, NewEntry, RawCommit, RawCommitted, Store, StoredState};
use ports::{StoreError, Version};
use serde::de::DeserializeOwned;
use serde::Serialize;

use crate::{Key, Loaded};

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

pub async fn commit<S: Lifecycle, K: Store>(
    store: &K,
    id: &Id<S>,
    read: Version,
    state: &S,
    step: StepOf<S>,
    key: Option<&Key>,
) -> Result<Committed<S::Refusal>, StoreError> {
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
        state: encoded(S::NAME, state)?,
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

fn encoded<T: Serialize>(what: &str, value: &T) -> Result<String, StoreError> {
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
