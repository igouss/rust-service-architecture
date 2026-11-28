use std::future::Future;

use domain::contact::{Contact, ContactId, Name};
use domain::{Id, Lifecycle};

#[cfg(feature = "test-util")]
pub mod conformance;
pub mod store;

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
