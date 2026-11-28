use std::num::NonZeroU32;

use domain::{Command, Id, Lifecycle, Undelivered};
use ports::store::{Entry, EntryKind, Store};
use ports::{Committed, Consumer, EntryId, Gateway, GatewayError, Key, Loaded, Moment, StoreError, Transition, Version};

pub mod shipping;

pub const ATTEMPTS: u32 = 8;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer<J> {
    Accepted(Version),
    Refused(J),
}

pub async fn handle<K: Store, C: Command + Clone>(
    store: &K,
    id: &Id<C::Reads>,
    command: C,
    key: Option<&Key>,
) -> Result<Answer<<C::Reads as Lifecycle>::Refusal>, StoreError> {
    for _attempt in 0..ATTEMPTS {
        let loaded: Loaded<C::Reads> = ports::load(store, id).await?;
        if let Some(key) = key {
            if let Some(version) = ports::repeated(store, id, key).await? {
                return Ok(Answer::Accepted(version));
            }
        }
        let transition: Transition<C::Reads> = match ports::decide(command.clone(), loaded) {
            Ok(transition) => transition,
            Err(refusal) => return Ok(Answer::Refused(refusal)),
        };
        match ports::commit(store, id, transition, key).await? {
            Committed::Accepted(version) | Committed::Repeated(version) => return Ok(Answer::Accepted(version)),
            Committed::Taken(refusal) => return Ok(Answer::Refused(refusal)),
            Committed::Conflict => {}
        }
    }
    Err(StoreError::Contended {
        lifecycle: <C::Reads as Lifecycle>::NAME,
        attempts: ATTEMPTS,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Retry {
    pub attempts: NonZeroU32,
    pub first: u64,
    pub longest: u64,
    pub lease: u64,
}

impl Retry {
    pub fn again(&self, now: Moment, failures: u32) -> Moment {
        let doubled: u64 = self.first.saturating_mul(1u64.checked_shl(failures.saturating_sub(1)).unwrap_or(u64::MAX));
        Moment::new(now.get().saturating_add(doubled.min(self.longest)))
    }

    pub fn until(&self, now: Moment) -> Moment {
        Moment::new(now.get().saturating_add(self.lease))
    }
}

pub async fn relay<S, C, G, K>(store: &K, gateway: &G, limit: usize, retry: &Retry, now: Moment) -> Result<usize, StoreError>
where
    S: Lifecycle,
    C: Command<Reads = S> + Clone + From<G::Reply> + From<Undelivered<S::Request>>,
    G: Gateway<S::Request>,
    K: Store,
{
    let claimed: Vec<Entry> = store.claim(S::NAME, EntryKind::Request, limit, now, retry.until(now)).await?;
    let mut performed: usize = 0;
    for entry in claimed {
        let request: S::Request = match ports::decoded(S::NAME, &entry.body) {
            Ok(request) => request,
            Err(error) => {
                store.park(entry.id, &format!("{error:?}")).await?;
                continue;
            }
        };
        let id: Id<S> = Id::new(entry.stream.clone());
        let failures: u32 = entry.attempts.saturating_add(1);
        match gateway.perform(entry.id, &entry.stream, &request).await {
            Ok(reply) => match settle(store, &id, C::from(reply), entry.id).await {
                Ok(()) => {
                    store.done(entry.id).await?;
                    performed += 1;
                }
                Err(down @ StoreError::Unavailable { .. }) => return Err(down),
                Err(error @ (StoreError::Corrupt { .. } | StoreError::Unencodable { .. } | StoreError::Contended { .. })) => {
                    store.park(entry.id, &format!("{error:?}")).await?
                }
            },
            Err(GatewayError::Unavailable { .. }) if failures < retry.attempts.get() => store.failed(entry.id, retry.again(now, failures)).await?,
            Err(GatewayError::Unavailable { cause } | GatewayError::Rejected { cause }) => {
                match settle(store, &id, C::from(Undelivered { request }), entry.id).await {
                    Ok(()) => store.park(entry.id, &cause).await?,
                    Err(down @ StoreError::Unavailable { .. }) => return Err(down),
                    Err(error @ (StoreError::Corrupt { .. } | StoreError::Unencodable { .. } | StoreError::Contended { .. })) => {
                        store.park(entry.id, &format!("{cause}: {error:?}")).await?
                    }
                }
            }
        }
    }
    Ok(performed)
}

async fn settle<K: Store, C: Command + Clone>(store: &K, id: &Id<C::Reads>, command: C, entry: EntryId) -> Result<(), StoreError> {
    handle(store, id, command, Some(&Key::of(entry)))
        .await
        .map(|_answer: Answer<<C::Reads as Lifecycle>::Refusal>| ())
}

pub async fn consume<S, F, K>(store: &K, consumer: &F, limit: usize, retry: &Retry, now: Moment) -> Result<usize, StoreError>
where
    S: Lifecycle,
    F: Consumer<S>,
    K: Store,
{
    let claimed: Vec<Entry> = store.claim(S::NAME, EntryKind::Event, limit, now, retry.until(now)).await?;
    let mut consumed: usize = 0;
    for entry in claimed {
        let event: S::Event = match ports::decoded(S::NAME, &entry.body) {
            Ok(event) => event,
            Err(error) => {
                store.park(entry.id, &format!("{error:?}")).await?;
                continue;
            }
        };
        let id: Id<S> = Id::new(entry.stream.clone());
        match consumer.consume(entry.id, &id, &event).await {
            Ok(()) => {
                store.done(entry.id).await?;
                consumed += 1;
            }
            Err(StoreError::Unavailable { .. }) if entry.attempts.saturating_add(1) < retry.attempts.get() => {
                store.failed(entry.id, retry.again(now, entry.attempts.saturating_add(1))).await?
            }
            Err(error @ (StoreError::Unavailable { .. } | StoreError::Corrupt { .. } | StoreError::Unencodable { .. } | StoreError::Contended { .. })) => {
                store.park(entry.id, &format!("{error:?}")).await?
            }
        }
    }
    Ok(consumed)
}
