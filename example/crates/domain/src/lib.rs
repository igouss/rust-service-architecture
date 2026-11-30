use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

mod id;

pub use id::Id;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Never {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Moment(pub u64);

pub trait Lifecycle: Sized + Serialize + DeserializeOwned {
    const NAME: &'static str;
    type Event: Serialize + DeserializeOwned;
    type Request: Serialize + DeserializeOwned;
    type Refusal;
    fn initial() -> Self;
    fn evolve(self, event: &Self::Event) -> Self;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Claim<J> {
    pub space: &'static str,
    pub value: String,
    pub taken: J,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step<E, R, J> {
    pub events: Vec<E>,
    pub requests: Vec<R>,
    pub deferred: Vec<(Moment, R)>,
    pub claims: Vec<Claim<J>>,
}

impl<E, R, J> Step<E, R, J> {
    pub fn events(events: Vec<E>) -> Step<E, R, J> {
        Step {
            events,
            requests: Vec::new(),
            deferred: Vec::new(),
            claims: Vec::new(),
        }
    }
}

pub type StepOf<S> = Step<<S as Lifecycle>::Event, <S as Lifecycle>::Request, <S as Lifecycle>::Refusal>;

pub trait Command {
    type Reads: Lifecycle;
    fn decide(self, state: &Self::Reads) -> Result<StepOf<Self::Reads>, <Self::Reads as Lifecycle>::Refusal>;
}

pub type Target<C> = Id<<C as Command>::Reads>;

pub trait Consumer {
    const NAME: &'static str;
    type Of: Lifecycle;
    type Submits: Command;
    fn consume(stream: &Id<Self::Of>, event: &<Self::Of as Lifecycle>::Event) -> Option<(Target<Self::Submits>, Self::Submits)>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Undelivered<R> {
    pub request: R,
    pub at: Moment,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Arrived<T> {
    pub reply: T,
    pub at: Moment,
}
