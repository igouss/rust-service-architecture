use std::num::NonZeroU64;

use serde::{Deserialize, Serialize};

use domain::{Arrived, Command, Lifecycle, Step, StepOf, Undelivered};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Amount(NonZeroU64);

impl Amount {
    pub fn new(cents: u64) -> Option<Amount> {
        NonZeroU64::new(cents).map(Amount)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Payment {
    Absent,
    Charging { amount: Amount },
    Charged { amount: Amount },
    Failed { amount: Amount },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PaymentEvent {
    ChargeRequested { amount: Amount },
    Charged,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PaymentRequest {
    Charge { amount: Amount },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaymentRefusal {
    AlreadyRequested,
    NotCharging,
}

impl Lifecycle for Payment {
    const NAME: &'static str = "payment";
    type Event = PaymentEvent;
    type Request = PaymentRequest;
    type Refusal = PaymentRefusal;

    fn initial() -> Payment {
        Payment::Absent
    }

    fn evolve(self, event: &PaymentEvent) -> Payment {
        match (self, event) {
            (Payment::Absent, PaymentEvent::ChargeRequested { amount }) => Payment::Charging { amount: *amount },
            (Payment::Charging { amount }, PaymentEvent::Charged) => Payment::Charged { amount },
            (Payment::Charging { amount }, PaymentEvent::Failed) => Payment::Failed { amount },
            (state @ (Payment::Charging { .. } | Payment::Charged { .. } | Payment::Failed { .. }), PaymentEvent::ChargeRequested { .. }) => state,
            (state @ (Payment::Absent | Payment::Charged { .. } | Payment::Failed { .. }), PaymentEvent::Charged | PaymentEvent::Failed) => state,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Charge {
    pub amount: Amount,
}

impl Command for Charge {
    type Reads = Payment;

    /// While the payment is `Absent`, when `Charge` is decided, `decide` shall emit `ChargeRequested` and request `Charge` with the amount.
    /// If the payment is not `Absent`, then `decide` shall refuse with `AlreadyRequested`.
    fn decide(self, state: &Payment) -> Result<StepOf<Payment>, PaymentRefusal> {
        match state {
            Payment::Absent => Ok(Step {
                events: vec![PaymentEvent::ChargeRequested { amount: self.amount }],
                requests: vec![PaymentRequest::Charge { amount: self.amount }],
                deferred: Vec::new(),
                claims: Vec::new(),
            }),
            Payment::Charging { .. } | Payment::Charged { .. } | Payment::Failed { .. } => Err(PaymentRefusal::AlreadyRequested),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChargeReply {
    Charged,
    Declined,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Settle {
    Charged,
    Failed,
}

impl From<Arrived<ChargeReply>> for Settle {
    fn from(arrived: Arrived<ChargeReply>) -> Settle {
        match arrived.reply {
            ChargeReply::Charged => Settle::Charged,
            ChargeReply::Declined => Settle::Failed,
        }
    }
}

impl From<Undelivered<PaymentRequest>> for Settle {
    fn from(_undelivered: Undelivered<PaymentRequest>) -> Settle {
        Settle::Failed
    }
}

impl Command for Settle {
    type Reads = Payment;

    /// While the payment is `Charging`, when `Settle::Charged` is decided, `decide` shall emit `Charged`.
    /// While the payment is `Charging`, when `Settle::Failed` is decided, `decide` shall emit `Failed`.
    /// If the payment is not `Charging`, then `decide` shall refuse with `NotCharging`.
    fn decide(self, state: &Payment) -> Result<StepOf<Payment>, PaymentRefusal> {
        match (state, self) {
            (Payment::Charging { .. }, Settle::Charged) => Ok(Step::events(vec![PaymentEvent::Charged])),
            (Payment::Charging { .. }, Settle::Failed) => Ok(Step::events(vec![PaymentEvent::Failed])),
            (Payment::Absent | Payment::Charged { .. } | Payment::Failed { .. }, Settle::Charged | Settle::Failed) => Err(PaymentRefusal::NotCharging),
        }
    }
}
