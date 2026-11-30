use std::num::NonZeroU32;
use std::sync::Arc;

use domain::{Command, Id, Lifecycle, StepOf, Undelivered};
use ports::store::{Entry, EntryKind, Store};
use ports::{Consumer, EntryId, Gateway, GatewayError, Moment, StoreError, Version};

use stored::Committed;

mod stored;

pub const ATTEMPTS: u32 = 8;
const RELAY: &str = "relay";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer<J> {
    Accepted(Version),
    Refused(J),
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

    pub fn of(consumer: &str, entry: EntryId) -> Key {
        Key(format!("entry-{consumer}-{}", entry.get()))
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

pub struct Application<K> {
    store: Arc<K>,
}

impl<K> Clone for Application<K> {
    fn clone(&self) -> Application<K> {
        Application {
            store: Arc::clone(&self.store),
        }
    }
}

impl<K> Application<K> {
    pub fn new(store: K) -> Application<K> {
        Application { store: Arc::new(store) }
    }
}

impl<K: Store> Application<K> {
    pub async fn load<S: Lifecycle>(&self, id: &Id<S>) -> Result<Loaded<S>, StoreError> {
        stored::load(self.store.as_ref(), id).await
    }

    pub async fn handle<C: Command + Clone>(
        &self,
        id: &Id<C::Reads>,
        command: C,
        key: Option<&Key>,
    ) -> Result<Answer<<C::Reads as Lifecycle>::Refusal>, StoreError> {
        let store: &K = self.store.as_ref();
        for _attempt in 0..ATTEMPTS {
            let loaded: Loaded<C::Reads> = stored::load(store, id).await?;
            if let Some(key) = key {
                if let Some(version) = stored::repeated(store, id, key).await? {
                    return Ok(Answer::Accepted(version));
                }
            }
            let step: StepOf<C::Reads> = match command.clone().decide(&loaded.state) {
                Ok(step) => step,
                Err(refusal) => return Ok(Answer::Refused(refusal)),
            };
            let state: C::Reads = step.events.iter().fold(loaded.state, C::Reads::evolve);
            match stored::commit(store, id, loaded.version, &state, step, key).await? {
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

    pub async fn relay<C, G>(&self, gateway: &G, limit: usize, retry: &Retry, now: Moment) -> Result<usize, StoreError>
    where
        C: Command + Clone + From<G::Reply> + From<Undelivered<<C::Reads as Lifecycle>::Request>>,
        G: Gateway<<C::Reads as Lifecycle>::Request>,
    {
        let store: &K = self.store.as_ref();
        let name: &'static str = <C::Reads as Lifecycle>::NAME;
        let claimed: Vec<Entry> = store.claim(RELAY, name, EntryKind::Request, limit, now, retry.until(now)).await?;
        let mut performed: usize = 0;
        for entry in claimed {
            let request: <C::Reads as Lifecycle>::Request = match stored::decoded(name, &entry.body) {
                Ok(request) => request,
                Err(error) => {
                    store.park(entry.id, RELAY, &format!("{error:?}")).await?;
                    continue;
                }
            };
            let id: Id<C::Reads> = Id::new(entry.stream.clone());
            let failures: u32 = entry.attempts.saturating_add(1);
            match gateway.perform(entry.id, &entry.stream, &request).await {
                Ok(reply) => match self.settle(&id, C::from(reply), entry.id).await {
                    Ok(()) => {
                        store.done(entry.id, RELAY).await?;
                        performed += 1;
                    }
                    Err(down @ StoreError::Unavailable { .. }) => return Err(down),
                    Err(error @ (StoreError::Corrupt { .. } | StoreError::Unencodable { .. } | StoreError::Contended { .. })) => {
                        store.park(entry.id, RELAY, &format!("{error:?}")).await?
                    }
                },
                Err(GatewayError::Unavailable { .. }) if failures < retry.attempts.get() => store.failed(entry.id, RELAY, retry.again(now, failures)).await?,
                Err(GatewayError::Unavailable { cause } | GatewayError::Rejected { cause }) => {
                    match self.settle(&id, C::from(Undelivered { request }), entry.id).await {
                        Ok(()) => store.park(entry.id, RELAY, &cause).await?,
                        Err(down @ StoreError::Unavailable { .. }) => return Err(down),
                        Err(error @ (StoreError::Corrupt { .. } | StoreError::Unencodable { .. } | StoreError::Contended { .. })) => {
                            store.park(entry.id, RELAY, &format!("{cause}: {error:?}")).await?
                        }
                    }
                }
            }
        }
        Ok(performed)
    }

    async fn settle<C: Command + Clone>(&self, id: &Id<C::Reads>, command: C, entry: EntryId) -> Result<(), StoreError> {
        self.handle(id, command, Some(&Key::of(RELAY, entry)))
            .await
            .map(|_answer: Answer<<C::Reads as Lifecycle>::Refusal>| ())
    }

    pub async fn consume<S: Lifecycle, F: Consumer<S>>(&self, consumer: &F, limit: usize, retry: &Retry, now: Moment) -> Result<usize, StoreError> {
        let store: &K = self.store.as_ref();
        let claimed: Vec<Entry> = store.claim(F::NAME, S::NAME, EntryKind::Event, limit, now, retry.until(now)).await?;
        let mut consumed: usize = 0;
        for entry in claimed {
            let event: S::Event = match stored::decoded(S::NAME, &entry.body) {
                Ok(event) => event,
                Err(error) => {
                    store.park(entry.id, F::NAME, &format!("{error:?}")).await?;
                    continue;
                }
            };
            let id: Id<S> = Id::new(entry.stream.clone());
            match consumer.consume(entry.id, &id, &event).await {
                Ok(()) => {
                    store.done(entry.id, F::NAME).await?;
                    consumed += 1;
                }
                Err(StoreError::Unavailable { .. }) if entry.attempts.saturating_add(1) < retry.attempts.get() => {
                    store.failed(entry.id, F::NAME, retry.again(now, entry.attempts.saturating_add(1))).await?
                }
                Err(error @ (StoreError::Unavailable { .. } | StoreError::Corrupt { .. } | StoreError::Unencodable { .. } | StoreError::Contended { .. })) => {
                    store.park(entry.id, F::NAME, &format!("{error:?}")).await?
                }
            }
        }
        Ok(consumed)
    }
}
