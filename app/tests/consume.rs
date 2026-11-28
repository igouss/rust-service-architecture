use std::num::NonZeroU32;
use std::sync::atomic::{AtomicUsize, Ordering};

use adapter_sqlite::Sqlite;
use app::shipping::{shipment_of, ShipWhenCharged};
use app::{Answer, Application, Loaded, Retry};
use domain::payment::{Amount, Authorize, Capture, Payment, PaymentEvent, PaymentRefusal, Settle};
use domain::shipment::Shipment;
use domain::Id;
use ports::store::{EntryKind, NewEntry, RawCommit, RawCommitted, Store};
use ports::{Consumer, EntryId, Moment, StoreError, Version};

#[path = "support/lost.rs"]
mod lost;
#[path = "support/opened.rs"]
mod opened;

use lost::DoneIsLost;
use opened::opened;

type Handled = Result<Answer<PaymentRefusal>, StoreError>;
type Consumed = Result<usize, StoreError>;

const BOUNDED: Retry = Retry {
    attempts: NonZeroU32::new(3).unwrap(),
    first: 10,
    longest: 100,
    lease: 30,
};

const ONCE: Retry = Retry {
    attempts: NonZeroU32::MIN,
    first: 10,
    longest: 100,
    lease: 30,
};

struct Failing {
    error: StoreError,
    calls: AtomicUsize,
}

impl Failing {
    fn with(error: StoreError) -> Failing {
        Failing {
            error,
            calls: AtomicUsize::new(0),
        }
    }

    fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

impl Consumer<Payment> for Failing {
    async fn consume(&self, _entry: EntryId, _stream: &Id<Payment>, _event: &PaymentEvent) -> Result<(), StoreError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Err(self.error.clone())
    }
}

fn amount() -> Amount {
    Amount::new(100).unwrap_or_else(|| panic!("100 cents is an amount"))
}

fn payment(id: &str) -> Id<Payment> {
    Id::new(id)
}

fn unavailable() -> StoreError {
    StoreError::Unavailable {
        cause: "pool exhausted".to_string(),
    }
}

async fn authorized(application: &Application<Sqlite>, id: &str) {
    let answer: Handled = application.handle(&payment(id), Authorize { amount: amount() }, None).await;
    assert_eq!(answer, Ok(Answer::Accepted(Version::new(1))));
}

async fn charged(application: &Application<Sqlite>, id: &str) {
    authorized(application, id).await;
    let captured: Handled = application.handle(&payment(id), Capture { amount: amount() }, None).await;
    let settled: Handled = application.handle(&payment(id), Settle::Charged, None).await;
    assert_eq!(
        (captured, settled),
        (Ok(Answer::Accepted(Version::new(2))), Ok(Answer::Accepted(Version::new(3))))
    );
}

async fn undecodable_event(store: &Sqlite) {
    let committed: Result<RawCommitted, StoreError> = store
        .commit(RawCommit {
            lifecycle: "payment",
            stream: "x".to_string(),
            read: Version::ZERO,
            state: "\"Absent\"".to_string(),
            entries: vec![NewEntry {
                kind: EntryKind::Event,
                body: "not json".to_string(),
            }],
            claims: Vec::new(),
            key: None,
        })
        .await;
    assert_eq!(committed, Ok(RawCommitted::Done));
}

async fn shipment(application: &Application<Sqlite>, id: &str) -> (Version, Shipment) {
    let loaded: Loaded<Shipment> = application
        .shipment(&shipment_of(&payment(id)))
        .await
        .unwrap_or_else(|error: StoreError| panic!("load of shipment {id} failed: {error:?}"));
    (loaded.version(), *loaded.state())
}

async fn consumed<K: Store, F: Consumer<Payment>>(application: &Application<K>, consumer: &F, limit: usize, retry: &Retry, now: u64) -> Consumed {
    application.consume::<Payment, F>(consumer, limit, retry, Moment::new(now)).await
}

#[test]
fn shipment_of_a_payment_has_the_payments_id() {
    assert_eq!(shipment_of(&payment("p")), Id::<Shipment>::new("p"));
}

#[tokio::test]
async fn charged_payment_ships_its_shipment() {
    let store: Sqlite = opened();
    let application: Application<Sqlite> = Application::new(store.clone());
    charged(&application, "p").await;
    let shipper: ShipWhenCharged<Sqlite> = ShipWhenCharged {
        application: application.clone(),
    };
    assert_eq!(consumed(&application, &shipper, 10, &BOUNDED, 0).await, Ok(3));
    assert_eq!(shipment(&application, "p").await, (Version::new(1), Shipment::Shipped));
}

#[tokio::test]
async fn events_other_than_charged_ship_nothing() {
    let store: Sqlite = opened();
    let application: Application<Sqlite> = Application::new(store.clone());
    authorized(&application, "p").await;
    let shipper: ShipWhenCharged<Sqlite> = ShipWhenCharged {
        application: application.clone(),
    };
    assert_eq!(consumed(&application, &shipper, 10, &BOUNDED, 0).await, Ok(1));
    assert_eq!(store.load("shipment", "p").await, Ok(None));
}

#[tokio::test]
async fn consumed_event_is_never_delivered_again() {
    let store: Sqlite = opened();
    let application: Application<Sqlite> = Application::new(store.clone());
    charged(&application, "p").await;
    let shipper: ShipWhenCharged<Sqlite> = ShipWhenCharged {
        application: application.clone(),
    };
    let first: Consumed = consumed(&application, &shipper, 10, &BOUNDED, 0).await;
    let later: Consumed = consumed(&application, &shipper, 10, &BOUNDED, 1000).await;
    assert_eq!((first, later), (Ok(3), Ok(0)));
}

#[tokio::test]
async fn second_delivery_after_a_lost_done_leaves_it_shipped_and_answers_nothing_new() {
    let store: Sqlite = opened();
    let application: Application<Sqlite> = Application::new(store.clone());
    charged(&application, "p").await;
    let lost: Application<DoneIsLost<'_>> = Application::new(DoneIsLost { inner: &store });
    let shipper: ShipWhenCharged<Sqlite> = ShipWhenCharged {
        application: application.clone(),
    };
    let before_charged: Consumed = consumed(&application, &shipper, 2, &BOUNDED, 0).await;
    let crashed: Consumed = consumed(&lost, &shipper, 10, &BOUNDED, 0).await;
    let redelivered: Consumed = consumed(&lost, &shipper, 10, &BOUNDED, 30).await;
    let down: StoreError = StoreError::Unavailable {
        cause: lost::DONE_LOST.to_string(),
    };
    assert_eq!((before_charged, crashed, redelivered), (Ok(2), Err(down.clone()), Err(down)));
    assert_eq!(shipment(&application, "p").await, (Version::new(1), Shipment::Shipped));
    assert_eq!(lost::bodies(&store, "shipment", EntryKind::Event).await.len(), 1);
}

#[tokio::test]
async fn consume_with_no_event_consumes_nothing() {
    let store: Sqlite = opened();
    let application: Application<Sqlite> = Application::new(store.clone());
    let failing: Failing = Failing::with(unavailable());
    assert_eq!((consumed(&application, &failing, 10, &BOUNDED, 0).await, failing.calls()), (Ok(0), 0));
}

#[tokio::test]
async fn consume_with_limit_zero_consumes_nothing() {
    let store: Sqlite = opened();
    let application: Application<Sqlite> = Application::new(store.clone());
    charged(&application, "p").await;
    let failing: Failing = Failing::with(unavailable());
    assert_eq!((consumed(&application, &failing, 0, &BOUNDED, 0).await, failing.calls()), (Ok(0), 0));
}

#[tokio::test]
async fn consume_with_limit_one_consumes_one_of_many() {
    let store: Sqlite = opened();
    let application: Application<Sqlite> = Application::new(store.clone());
    charged(&application, "p").await;
    let shipper: ShipWhenCharged<Sqlite> = ShipWhenCharged {
        application: application.clone(),
    };
    assert_eq!(consumed(&application, &shipper, 1, &BOUNDED, 0).await, Ok(1));
}

#[tokio::test]
async fn unavailable_below_the_bound_is_hidden_until_the_wait_ends() {
    let store: Sqlite = opened();
    let application: Application<Sqlite> = Application::new(store.clone());
    authorized(&application, "p").await;
    let failing: Failing = Failing::with(unavailable());
    let first: Consumed = consumed(&application, &failing, 10, &BOUNDED, 0).await;
    let early: Consumed = consumed(&application, &failing, 10, &BOUNDED, 9).await;
    assert_eq!((first, early, failing.calls()), (Ok(0), Ok(0), 1));
}

#[tokio::test]
async fn unavailable_below_the_bound_is_delivered_again_after_the_wait() {
    let store: Sqlite = opened();
    let application: Application<Sqlite> = Application::new(store.clone());
    authorized(&application, "p").await;
    let failing: Failing = Failing::with(unavailable());
    let first: Consumed = consumed(&application, &failing, 10, &BOUNDED, 0).await;
    let again: Consumed = consumed(&application, &failing, 10, &BOUNDED, 10).await;
    assert_eq!((first, again, failing.calls()), (Ok(0), Ok(0), 2));
}

#[tokio::test]
async fn unavailable_at_the_bound_parks_the_entry() {
    let store: Sqlite = opened();
    let application: Application<Sqlite> = Application::new(store.clone());
    authorized(&application, "p").await;
    let failing: Failing = Failing::with(unavailable());
    let first: Consumed = consumed(&application, &failing, 10, &ONCE, 0).await;
    let later: Consumed = consumed(&application, &failing, 10, &ONCE, 1000).await;
    assert_eq!((first, later, failing.calls()), (Ok(0), Ok(0), 1));
}

#[tokio::test]
async fn corrupt_parks_the_entry_below_the_bound() {
    let store: Sqlite = opened();
    let application: Application<Sqlite> = Application::new(store.clone());
    authorized(&application, "p").await;
    let failing: Failing = Failing::with(StoreError::Corrupt {
        what: "shipment".to_string(),
        cause: "bad json".to_string(),
    });
    let first: Consumed = consumed(&application, &failing, 10, &BOUNDED, 0).await;
    let later: Consumed = consumed(&application, &failing, 10, &BOUNDED, 1000).await;
    assert_eq!((first, later, failing.calls()), (Ok(0), Ok(0), 1));
}

#[tokio::test]
async fn undecodable_event_is_parked_and_the_batch_goes_on() {
    let store: Sqlite = opened();
    let application: Application<Sqlite> = Application::new(store.clone());
    undecodable_event(&store).await;
    charged(&application, "p").await;
    let shipper: ShipWhenCharged<Sqlite> = ShipWhenCharged {
        application: application.clone(),
    };
    let first: Consumed = consumed(&application, &shipper, 10, &BOUNDED, 0).await;
    let later: Consumed = consumed(&application, &shipper, 10, &BOUNDED, 1000).await;
    assert_eq!((first, later), (Ok(3), Ok(0)));
    assert_eq!(shipment(&application, "p").await, (Version::new(1), Shipment::Shipped));
}
