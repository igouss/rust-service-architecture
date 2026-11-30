use std::fmt::Debug;
use std::num::NonZeroU32;
use std::sync::Arc;

use domain::{Arrived, Command, Consumer, Id, Lifecycle, StepOf, Target, Undelivered};
use ports::store::{Entry, EntryKind, Store};
use ports::{EntryId, Gateway, GatewayError, Moment, StoreError, Version};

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

    fn of(consumer: &str, entry: EntryId) -> Key {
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
        Moment(now.0.saturating_add(doubled.min(self.longest)))
    }

    pub fn until(&self, now: Moment) -> Moment {
        Moment(now.0.saturating_add(self.lease))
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

    pub async fn relay<C, G>(&self, gateway: &G, limit: usize, retry: &Retry, clock: fn() -> Moment) -> Result<usize, StoreError>
    where
        C: Command + Clone + From<Arrived<G::Reply>> + From<Undelivered<<C::Reads as Lifecycle>::Request>>,
        G: Gateway<<C::Reads as Lifecycle>::Request>,
        <C::Reads as Lifecycle>::Refusal: Debug,
    {
        let store: &K = self.store.as_ref();
        let name: &'static str = <C::Reads as Lifecycle>::NAME;
        let now: Moment = clock();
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
            let replied: Result<G::Reply, GatewayError> = match exhausted(&entry, retry) {
                Some(cause) => Err(GatewayError::Unavailable { cause }),
                None => gateway.perform(entry.id, &entry.stream, &request).await,
            };
            let parked: Option<String> = match replied {
                Ok(reply) => self.submit(&id, C::from(Arrived { reply, at: clock() }), RELAY, entry.id).await?,
                Err(GatewayError::Unavailable { .. }) if entry.attempts < retry.attempts.get() => {
                    store.failed(entry.id, RELAY, retry.again(now, entry.attempts)).await?;
                    continue;
                }
                Err(GatewayError::Unavailable { cause } | GatewayError::Rejected { cause }) => {
                    match self.submit(&id, C::from(Undelivered { request, at: clock() }), RELAY, entry.id).await? {
                        Some(also) => Some(format!("{cause}: {also}")),
                        None => Some(cause),
                    }
                }
            };
            performed += self.finish(entry.id, RELAY, parked).await?;
        }
        Ok(performed)
    }

    pub async fn consume<F: Consumer>(&self, limit: usize, retry: &Retry, now: Moment) -> Result<usize, StoreError>
    where
        F::Submits: Clone,
        <<F::Submits as Command>::Reads as Lifecycle>::Refusal: Debug,
    {
        let store: &K = self.store.as_ref();
        let name: &'static str = <F::Of as Lifecycle>::NAME;
        let claimed: Vec<Entry> = store.claim(F::NAME, name, EntryKind::Event, limit, now, retry.until(now)).await?;
        let mut consumed: usize = 0;
        for entry in claimed {
            let event: <F::Of as Lifecycle>::Event = match stored::decoded(name, &entry.body) {
                Ok(event) => event,
                Err(error) => {
                    store.park(entry.id, F::NAME, &format!("{error:?}")).await?;
                    continue;
                }
            };
            let parked: Option<String> = match (exhausted(&entry, retry), F::consume(&Id::new(entry.stream.clone()), &event)) {
                (Some(cause), _submits) => Some(cause),
                (None, Some((target, command))) => self.submit::<F::Submits>(&target, command, F::NAME, entry.id).await?,
                (None, None) => None,
            };
            consumed += self.finish(entry.id, F::NAME, parked).await?;
        }
        Ok(consumed)
    }

    async fn submit<C: Command + Clone>(&self, target: &Target<C>, command: C, consumer: &'static str, entry: EntryId) -> Result<Option<String>, StoreError>
    where
        <C::Reads as Lifecycle>::Refusal: Debug,
    {
        match self.handle(target, command, Some(&Key::of(consumer, entry))).await {
            Ok(Answer::Accepted(_version)) => Ok(None),
            Ok(Answer::Refused(refusal)) => Ok(Some(format!("refused: {refusal:?}"))),
            Err(down @ StoreError::Unavailable { .. }) => Err(down),
            Err(error @ (StoreError::Corrupt { .. } | StoreError::Unencodable { .. } | StoreError::Contended { .. })) => Ok(Some(format!("{error:?}"))),
        }
    }

    async fn finish(&self, entry: EntryId, consumer: &'static str, parked: Option<String>) -> Result<usize, StoreError> {
        match parked {
            None => self.store.done(entry, consumer).await.map(|()| 1),
            Some(cause) => self.store.park(entry, consumer, &cause).await.map(|()| 0),
        }
    }
}

fn exhausted(entry: &Entry, retry: &Retry) -> Option<String> {
    (entry.attempts > retry.attempts.get()).then(|| format!("claimed {} times without an outcome", entry.attempts))
}
