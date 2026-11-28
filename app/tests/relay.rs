use std::num::NonZeroU32;
use std::sync::atomic::{AtomicUsize, Ordering};

use adapter_sqlite::Sqlite;
use app::{Answer, Application, Loaded, Retry};
use domain::payment::{Amount, Authorize, Capture, ChargeReply, Failure, Payment, PaymentRefusal, PaymentRequest, Settle};
use domain::Id;
use ports::store::{EntryKind, NewEntry, RawCommit, RawCommitted, Store};
use ports::{EntryId, Gateway, GatewayError, Moment, StoreError, Version};

#[path = "support/conflicting.rs"]
mod conflicting;
#[path = "support/lost.rs"]
mod lost;
#[path = "support/opened.rs"]
mod opened;

use conflicting::AlwaysConflicts;
use lost::DoneIsLost;
use opened::opened;

type Handled = Result<Answer<PaymentRefusal>, StoreError>;
type Relayed = Result<usize, StoreError>;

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

struct Replying {
    answer: Result<ChargeReply, GatewayError>,
    calls: AtomicUsize,
}

impl Replying {
    fn with(answer: Result<ChargeReply, GatewayError>) -> Replying {
        Replying {
            answer,
            calls: AtomicUsize::new(0),
        }
    }

    fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

impl Gateway<PaymentRequest> for Replying {
    type Reply = ChargeReply;

    async fn perform(&self, _entry: EntryId, _stream: &str, _request: &PaymentRequest) -> Result<ChargeReply, GatewayError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        self.answer.clone()
    }
}

fn amount() -> Amount {
    Amount::new(100).unwrap_or_else(|| panic!("100 cents is an amount"))
}

fn payment(id: &str) -> Id<Payment> {
    Id::new(id)
}

fn unavailable() -> GatewayError {
    GatewayError::Unavailable { cause: "timeout".to_string() }
}

async fn charging(application: &Application<Sqlite>, id: &str) {
    let authorized: Handled = application.handle(&payment(id), Authorize { amount: amount() }, None).await;
    let captured: Handled = application.handle(&payment(id), Capture { amount: amount() }, None).await;
    assert_eq!(
        (authorized, captured),
        (Ok(Answer::Accepted(Version::new(1))), Ok(Answer::Accepted(Version::new(2))))
    );
}

async fn undecodable(store: &Sqlite, kind: EntryKind) {
    let committed: Result<RawCommitted, StoreError> = store
        .commit(RawCommit {
            lifecycle: "payment",
            stream: "x".to_string(),
            read: Version::ZERO,
            state: "\"Absent\"".to_string(),
            entries: vec![NewEntry {
                kind,
                body: "not json".to_string(),
            }],
            claims: Vec::new(),
            key: None,
        })
        .await;
    assert_eq!(committed, Ok(RawCommitted::Done));
}

async fn loaded(application: &Application<Sqlite>, id: &str) -> (Version, Payment) {
    let loaded: Loaded<Payment> = application
        .payment(&payment(id))
        .await
        .unwrap_or_else(|error: StoreError| panic!("load of payment {id} failed: {error:?}"));
    (loaded.version(), loaded.state().clone())
}

async fn relayed<K: Store>(application: &Application<K>, gateway: &Replying, limit: usize, retry: &Retry, now: u64) -> Relayed {
    application.relay::<Settle, Replying>(gateway, limit, retry, Moment::new(now)).await
}

#[tokio::test]
async fn charged_reply_settles_the_payment_charged() {
    let store: Sqlite = opened();
    let application: Application<Sqlite> = Application::new(store.clone());
    charging(&application, "p").await;
    let gateway: Replying = Replying::with(Ok(ChargeReply::Charged));
    assert_eq!(relayed(&application, &gateway, 10, &BOUNDED, 0).await, Ok(1));
    assert_eq!(loaded(&application, "p").await, (Version::new(3), Payment::Charged { amount: amount() }));
}

#[tokio::test]
async fn declined_reply_settles_the_payment_failed_declined() {
    let store: Sqlite = opened();
    let application: Application<Sqlite> = Application::new(store.clone());
    charging(&application, "p").await;
    let gateway: Replying = Replying::with(Ok(ChargeReply::Declined));
    assert_eq!(relayed(&application, &gateway, 10, &BOUNDED, 0).await, Ok(1));
    assert_eq!(
        loaded(&application, "p").await,
        (
            Version::new(3),
            Payment::Failed {
                amount: amount(),
                failure: Failure::Declined
            }
        )
    );
}

#[tokio::test]
async fn answered_request_is_never_claimed_again() {
    let store: Sqlite = opened();
    let application: Application<Sqlite> = Application::new(store.clone());
    charging(&application, "p").await;
    let gateway: Replying = Replying::with(Ok(ChargeReply::Charged));
    let first: Relayed = relayed(&application, &gateway, 10, &BOUNDED, 0).await;
    let later: Relayed = relayed(&application, &gateway, 10, &BOUNDED, 1000).await;
    assert_eq!((first, later, gateway.calls()), (Ok(1), Ok(0), 1));
}

#[tokio::test]
async fn unavailable_below_the_bound_leaves_the_payment_charging() {
    let store: Sqlite = opened();
    let application: Application<Sqlite> = Application::new(store.clone());
    charging(&application, "p").await;
    let gateway: Replying = Replying::with(Err(unavailable()));
    assert_eq!(relayed(&application, &gateway, 10, &BOUNDED, 0).await, Ok(0));
    assert_eq!(loaded(&application, "p").await, (Version::new(2), Payment::Charging { amount: amount() }));
}

#[tokio::test]
async fn unavailable_below_the_bound_is_hidden_until_the_wait_ends() {
    let store: Sqlite = opened();
    let application: Application<Sqlite> = Application::new(store.clone());
    charging(&application, "p").await;
    let gateway: Replying = Replying::with(Err(unavailable()));
    let first: Relayed = relayed(&application, &gateway, 10, &BOUNDED, 0).await;
    let early: Relayed = relayed(&application, &gateway, 10, &BOUNDED, 9).await;
    assert_eq!((first, early, gateway.calls()), (Ok(0), Ok(0), 1));
}

#[tokio::test]
async fn unavailable_below_the_bound_is_performed_again_after_the_wait() {
    let store: Sqlite = opened();
    let application: Application<Sqlite> = Application::new(store.clone());
    charging(&application, "p").await;
    let gateway: Replying = Replying::with(Err(unavailable()));
    let first: Relayed = relayed(&application, &gateway, 10, &BOUNDED, 0).await;
    let again: Relayed = relayed(&application, &gateway, 10, &BOUNDED, 10).await;
    assert_eq!((first, again, gateway.calls()), (Ok(0), Ok(0), 2));
}

#[tokio::test]
async fn second_unavailable_waits_double() {
    let store: Sqlite = opened();
    let application: Application<Sqlite> = Application::new(store.clone());
    charging(&application, "p").await;
    let gateway: Replying = Replying::with(Err(unavailable()));
    let first: Relayed = relayed(&application, &gateway, 10, &BOUNDED, 0).await;
    let second: Relayed = relayed(&application, &gateway, 10, &BOUNDED, 10).await;
    let early: Relayed = relayed(&application, &gateway, 10, &BOUNDED, 29).await;
    let third: Relayed = relayed(&application, &gateway, 10, &BOUNDED, 30).await;
    assert_eq!((first, second, early, third, gateway.calls()), (Ok(0), Ok(0), Ok(0), Ok(0), 3));
}

#[tokio::test]
async fn unavailable_at_the_bound_fails_the_payment_undeliverable() {
    let store: Sqlite = opened();
    let application: Application<Sqlite> = Application::new(store.clone());
    charging(&application, "p").await;
    let gateway: Replying = Replying::with(Err(unavailable()));
    assert_eq!(relayed(&application, &gateway, 10, &ONCE, 0).await, Ok(0));
    assert_eq!(
        loaded(&application, "p").await,
        (
            Version::new(3),
            Payment::Failed {
                amount: amount(),
                failure: Failure::Undeliverable
            }
        )
    );
}

#[tokio::test]
async fn unavailable_at_the_bound_parks_the_entry() {
    let store: Sqlite = opened();
    let application: Application<Sqlite> = Application::new(store.clone());
    charging(&application, "p").await;
    let gateway: Replying = Replying::with(Err(unavailable()));
    let first: Relayed = relayed(&application, &gateway, 10, &ONCE, 0).await;
    let later: Relayed = relayed(&application, &gateway, 10, &ONCE, 1000).await;
    assert_eq!((first, later, gateway.calls()), (Ok(0), Ok(0), 1));
}

#[tokio::test]
async fn rejected_fails_the_payment_undeliverable() {
    let store: Sqlite = opened();
    let application: Application<Sqlite> = Application::new(store.clone());
    charging(&application, "p").await;
    let gateway: Replying = Replying::with(Err(GatewayError::Rejected {
        cause: "invalid card".to_string(),
    }));
    assert_eq!(relayed(&application, &gateway, 10, &BOUNDED, 0).await, Ok(0));
    assert_eq!(
        loaded(&application, "p").await,
        (
            Version::new(3),
            Payment::Failed {
                amount: amount(),
                failure: Failure::Undeliverable
            }
        )
    );
}

#[tokio::test]
async fn rejected_parks_the_entry_below_the_bound() {
    let store: Sqlite = opened();
    let application: Application<Sqlite> = Application::new(store.clone());
    charging(&application, "p").await;
    let gateway: Replying = Replying::with(Err(GatewayError::Rejected {
        cause: "invalid card".to_string(),
    }));
    let first: Relayed = relayed(&application, &gateway, 10, &BOUNDED, 0).await;
    let later: Relayed = relayed(&application, &gateway, 10, &BOUNDED, 1000).await;
    assert_eq!((first, later, gateway.calls()), (Ok(0), Ok(0), 1));
}

#[tokio::test]
async fn reply_applied_twice_after_a_lost_done_changes_nothing() {
    let store: Sqlite = opened();
    let application: Application<Sqlite> = Application::new(store.clone());
    charging(&application, "p").await;
    let lost: Application<DoneIsLost<'_>> = Application::new(DoneIsLost { inner: &store });
    let gateway: Replying = Replying::with(Ok(ChargeReply::Charged));
    let crashed: Relayed = relayed(&lost, &gateway, 10, &BOUNDED, 0).await;
    let redelivered: Relayed = relayed(&lost, &gateway, 10, &BOUNDED, 30).await;
    let down: StoreError = StoreError::Unavailable {
        cause: lost::DONE_LOST.to_string(),
    };
    assert_eq!((crashed, redelivered, gateway.calls()), (Err(down.clone()), Err(down), 2));
    assert_eq!(loaded(&application, "p").await, (Version::new(3), Payment::Charged { amount: amount() }));
    assert_eq!(lost::bodies(&store, "payment", EntryKind::Event).await.len(), 3);
}

#[tokio::test]
async fn relay_with_no_request_performs_nothing() {
    let store: Sqlite = opened();
    let application: Application<Sqlite> = Application::new(store.clone());
    let gateway: Replying = Replying::with(Ok(ChargeReply::Charged));
    assert_eq!((relayed(&application, &gateway, 10, &BOUNDED, 0).await, gateway.calls()), (Ok(0), 0));
}

#[tokio::test]
async fn relay_with_limit_zero_performs_nothing() {
    let store: Sqlite = opened();
    let application: Application<Sqlite> = Application::new(store.clone());
    charging(&application, "p").await;
    let gateway: Replying = Replying::with(Ok(ChargeReply::Charged));
    assert_eq!((relayed(&application, &gateway, 0, &BOUNDED, 0).await, gateway.calls()), (Ok(0), 0));
}

#[tokio::test]
async fn relay_with_limit_one_performs_one_of_many() {
    let store: Sqlite = opened();
    let application: Application<Sqlite> = Application::new(store.clone());
    charging(&application, "p").await;
    charging(&application, "q").await;
    let gateway: Replying = Replying::with(Ok(ChargeReply::Charged));
    assert_eq!((relayed(&application, &gateway, 1, &BOUNDED, 0).await, gateway.calls()), (Ok(1), 1));
}

#[tokio::test]
async fn relay_performs_many() {
    let store: Sqlite = opened();
    let application: Application<Sqlite> = Application::new(store.clone());
    charging(&application, "p").await;
    charging(&application, "q").await;
    let gateway: Replying = Replying::with(Ok(ChargeReply::Charged));
    assert_eq!((relayed(&application, &gateway, 10, &BOUNDED, 0).await, gateway.calls()), (Ok(2), 2));
    assert_eq!(
        (loaded(&application, "p").await, loaded(&application, "q").await),
        (
            (Version::new(3), Payment::Charged { amount: amount() }),
            (Version::new(3), Payment::Charged { amount: amount() })
        )
    );
}

#[tokio::test]
async fn undecodable_request_is_parked_and_the_batch_goes_on() {
    let store: Sqlite = opened();
    let application: Application<Sqlite> = Application::new(store.clone());
    undecodable(&store, EntryKind::Request).await;
    charging(&application, "p").await;
    let gateway: Replying = Replying::with(Ok(ChargeReply::Charged));
    let first: Relayed = relayed(&application, &gateway, 10, &BOUNDED, 0).await;
    let later: Relayed = relayed(&application, &gateway, 10, &BOUNDED, 1000).await;
    assert_eq!((first, later, gateway.calls()), (Ok(1), Ok(0), 1));
}

#[tokio::test]
async fn contended_settle_of_a_reply_parks_the_entry() {
    let store: Sqlite = opened();
    let application: Application<Sqlite> = Application::new(store.clone());
    charging(&application, "p").await;
    let conflicting: Application<AlwaysConflicts<'_>> = Application::new(AlwaysConflicts { inner: &store });
    let gateway: Replying = Replying::with(Ok(ChargeReply::Charged));
    let first: Relayed = relayed(&conflicting, &gateway, 10, &BOUNDED, 0).await;
    let later: Relayed = relayed(&application, &gateway, 10, &BOUNDED, 1000).await;
    assert_eq!((first, later, gateway.calls()), (Ok(0), Ok(0), 1));
}

#[tokio::test]
async fn contended_settle_of_a_rejection_parks_the_entry() {
    let store: Sqlite = opened();
    let application: Application<Sqlite> = Application::new(store.clone());
    charging(&application, "p").await;
    let conflicting: Application<AlwaysConflicts<'_>> = Application::new(AlwaysConflicts { inner: &store });
    let gateway: Replying = Replying::with(Err(GatewayError::Rejected {
        cause: "invalid card".to_string(),
    }));
    let first: Relayed = relayed(&conflicting, &gateway, 10, &BOUNDED, 0).await;
    let later: Relayed = relayed(&application, &gateway, 10, &BOUNDED, 1000).await;
    assert_eq!((first, later, gateway.calls()), (Ok(0), Ok(0), 1));
}
