use std::future::Future;

use domain::{Id, Lifecycle};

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
pub enum GatewayError {
    Unavailable { cause: String },
    Rejected { cause: String },
}

pub trait Gateway<R>: Send + Sync {
    type Reply: Send;
    fn perform(&self, entry: EntryId, stream: &str, request: &R) -> impl Future<Output = Result<Self::Reply, GatewayError>> + Send;
}

pub trait Consumer<S: Lifecycle>: Send + Sync {
    const NAME: &'static str;
    fn consume(&self, entry: EntryId, stream: &Id<S>, event: &S::Event) -> impl Future<Output = Result<(), StoreError>> + Send;
}
