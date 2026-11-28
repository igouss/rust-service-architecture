use std::num::NonZeroU64;

use serde::{Deserialize, Serialize};

use crate::{Command, Lifecycle, Step, StepOf, Undelivered};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Amount(NonZeroU64);

impl Amount {
    pub fn new(cents: u64) -> Option<Amount> {
        NonZeroU64::new(cents).map(Amount)
    }

    pub fn cents(self) -> u64 {
        self.0.get()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Failure {
    Declined,
    Undeliverable,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Payment {
    Absent,
    Authorized { amount: Amount },
    Charging { amount: Amount },
    Charged { amount: Amount },
    Failed { amount: Amount, failure: Failure },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PaymentEvent {
    Authorized { amount: Amount },
    ChargeRequested { amount: Amount },
    Charged,
    Failed { failure: Failure },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PaymentRequest {
    Charge { amount: Amount },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaymentRefusal {
    AlreadyAuthorized,
    NotAuthorized,
    ExceedsAuthorization,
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
            (Payment::Absent, PaymentEvent::Authorized { amount }) => Payment::Authorized { amount: *amount },
            (Payment::Authorized { .. }, PaymentEvent::ChargeRequested { amount }) => Payment::Charging { amount: *amount },
            (Payment::Charging { amount }, PaymentEvent::Charged) => Payment::Charged { amount },
            (Payment::Charging { amount }, PaymentEvent::Failed { failure }) => Payment::Failed { amount, failure: *failure },
            (
                state @ (Payment::Authorized { .. } | Payment::Charging { .. } | Payment::Charged { .. } | Payment::Failed { .. }),
                PaymentEvent::Authorized { .. },
            ) => state,
            (state @ (Payment::Absent | Payment::Charging { .. } | Payment::Charged { .. } | Payment::Failed { .. }), PaymentEvent::ChargeRequested { .. }) => {
                state
            }
            (
                state @ (Payment::Absent | Payment::Authorized { .. } | Payment::Charged { .. } | Payment::Failed { .. }),
                PaymentEvent::Charged | PaymentEvent::Failed { .. },
            ) => state,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Authorize {
    pub amount: Amount,
}

impl Command for Authorize {
    type Reads = Payment;

    /// While the payment is `Absent`, when `Authorize` is decided, `decide` shall emit `Authorized` with the amount.
    /// If the payment is not `Absent`, then `decide` shall refuse with `AlreadyAuthorized`.
    fn decide(self, state: &Payment) -> Result<StepOf<Payment>, PaymentRefusal> {
        match state {
            Payment::Absent => Ok(Step::events(vec![PaymentEvent::Authorized { amount: self.amount }])),
            Payment::Authorized { .. } | Payment::Charging { .. } | Payment::Charged { .. } | Payment::Failed { .. } => Err(PaymentRefusal::AlreadyAuthorized),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Capture {
    pub amount: Amount,
}

impl Command for Capture {
    type Reads = Payment;

    /// While the payment is `Authorized`, when the amount is at most the authorized amount, `decide` shall emit `ChargeRequested` with the amount and request `Charge` with it.
    /// While the payment is `Authorized`, if the amount exceeds the authorized amount, then `decide` shall refuse with `ExceedsAuthorization`.
    /// If the payment is not `Authorized`, then `decide` shall refuse with `NotAuthorized`.
    fn decide(self, state: &Payment) -> Result<StepOf<Payment>, PaymentRefusal> {
        match state {
            Payment::Authorized { amount } if self.amount <= *amount => Ok(Step {
                events: vec![PaymentEvent::ChargeRequested { amount: self.amount }],
                requests: vec![PaymentRequest::Charge { amount: self.amount }],
                claims: Vec::new(),
            }),
            Payment::Authorized { .. } => Err(PaymentRefusal::ExceedsAuthorization),
            Payment::Absent | Payment::Charging { .. } | Payment::Charged { .. } | Payment::Failed { .. } => Err(PaymentRefusal::NotAuthorized),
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
    Failed(Failure),
}

impl From<ChargeReply> for Settle {
    fn from(reply: ChargeReply) -> Settle {
        match reply {
            ChargeReply::Charged => Settle::Charged,
            ChargeReply::Declined => Settle::Failed(Failure::Declined),
        }
    }
}

impl From<Undelivered<PaymentRequest>> for Settle {
    fn from(_undelivered: Undelivered<PaymentRequest>) -> Settle {
        Settle::Failed(Failure::Undeliverable)
    }
}

impl Command for Settle {
    type Reads = Payment;

    /// While the payment is `Charging`, when `Settle::Charged` is decided, `decide` shall emit `Charged`.
    /// While the payment is `Charging`, when `Settle::Failed` is decided, `decide` shall emit `Failed` with its failure.
    /// If the payment is not `Charging`, then `decide` shall refuse with `NotCharging`.
    fn decide(self, state: &Payment) -> Result<StepOf<Payment>, PaymentRefusal> {
        match (state, self) {
            (Payment::Charging { .. }, Settle::Charged) => Ok(Step::events(vec![PaymentEvent::Charged])),
            (Payment::Charging { .. }, Settle::Failed(failure)) => Ok(Step::events(vec![PaymentEvent::Failed { failure }])),
            (Payment::Absent | Payment::Authorized { .. } | Payment::Charged { .. } | Payment::Failed { .. }, Settle::Charged | Settle::Failed(_)) => {
                Err(PaymentRefusal::NotCharging)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroU64;

    use super::{Amount, Authorize, Capture, Failure, Payment, PaymentEvent, PaymentRefusal, PaymentRequest, Settle};
    use crate::{Command, Lifecycle, Step};

    const ONE: Amount = Amount(NonZeroU64::MIN);
    const TWO: Amount = Amount(NonZeroU64::MIN.saturating_add(1));
    const THREE: Amount = Amount(NonZeroU64::MIN.saturating_add(2));

    #[test]
    fn authorize_while_absent_emits_authorized_with_the_amount() {
        assert_eq!(
            Authorize { amount: TWO }.decide(&Payment::Absent),
            Ok(Step::events(vec![PaymentEvent::Authorized { amount: TWO }]))
        );
    }

    #[test]
    fn authorize_when_not_absent_refuses_with_already_authorized() {
        assert_eq!(
            Authorize { amount: TWO }.decide(&Payment::Authorized { amount: TWO }),
            Err(PaymentRefusal::AlreadyAuthorized)
        );
        assert_eq!(
            Authorize { amount: TWO }.decide(&Payment::Charging { amount: TWO }),
            Err(PaymentRefusal::AlreadyAuthorized)
        );
        assert_eq!(
            Authorize { amount: TWO }.decide(&Payment::Charged { amount: TWO }),
            Err(PaymentRefusal::AlreadyAuthorized)
        );
        assert_eq!(
            Authorize { amount: TWO }.decide(&Payment::Failed {
                amount: TWO,
                failure: Failure::Declined
            }),
            Err(PaymentRefusal::AlreadyAuthorized)
        );
    }

    #[test]
    fn capture_while_authorized_at_most_the_authorized_amount_emits_charge_requested_and_requests_charge() {
        assert_eq!(
            Capture { amount: ONE }.decide(&Payment::Authorized { amount: TWO }),
            Ok(Step {
                events: vec![PaymentEvent::ChargeRequested { amount: ONE }],
                requests: vec![PaymentRequest::Charge { amount: ONE }],
                claims: Vec::new(),
            })
        );
        assert_eq!(
            Capture { amount: TWO }.decide(&Payment::Authorized { amount: TWO }),
            Ok(Step {
                events: vec![PaymentEvent::ChargeRequested { amount: TWO }],
                requests: vec![PaymentRequest::Charge { amount: TWO }],
                claims: Vec::new(),
            })
        );
    }

    #[test]
    fn capture_while_authorized_over_the_authorized_amount_refuses_with_exceeds_authorization() {
        assert_eq!(
            Capture { amount: THREE }.decide(&Payment::Authorized { amount: TWO }),
            Err(PaymentRefusal::ExceedsAuthorization)
        );
    }

    #[test]
    fn capture_when_not_authorized_refuses_with_not_authorized() {
        assert_eq!(Capture { amount: ONE }.decide(&Payment::Absent), Err(PaymentRefusal::NotAuthorized));
        assert_eq!(
            Capture { amount: ONE }.decide(&Payment::Charging { amount: TWO }),
            Err(PaymentRefusal::NotAuthorized)
        );
        assert_eq!(
            Capture { amount: ONE }.decide(&Payment::Charged { amount: TWO }),
            Err(PaymentRefusal::NotAuthorized)
        );
        assert_eq!(
            Capture { amount: ONE }.decide(&Payment::Failed {
                amount: TWO,
                failure: Failure::Declined
            }),
            Err(PaymentRefusal::NotAuthorized)
        );
    }

    #[test]
    fn settle_charged_while_charging_emits_charged() {
        assert_eq!(
            Settle::Charged.decide(&Payment::Charging { amount: TWO }),
            Ok(Step::events(vec![PaymentEvent::Charged]))
        );
    }

    #[test]
    fn settle_failed_while_charging_emits_failed_with_its_failure() {
        assert_eq!(
            Settle::Failed(Failure::Declined).decide(&Payment::Charging { amount: TWO }),
            Ok(Step::events(vec![PaymentEvent::Failed { failure: Failure::Declined }]))
        );
        assert_eq!(
            Settle::Failed(Failure::Undeliverable).decide(&Payment::Charging { amount: TWO }),
            Ok(Step::events(vec![PaymentEvent::Failed {
                failure: Failure::Undeliverable
            }]))
        );
    }

    #[test]
    fn settle_when_not_charging_refuses_with_not_charging() {
        assert_eq!(Settle::Charged.decide(&Payment::Absent), Err(PaymentRefusal::NotCharging));
        assert_eq!(Settle::Charged.decide(&Payment::Authorized { amount: TWO }), Err(PaymentRefusal::NotCharging));
        assert_eq!(
            Settle::Failed(Failure::Declined).decide(&Payment::Charged { amount: TWO }),
            Err(PaymentRefusal::NotCharging)
        );
        assert_eq!(
            Settle::Failed(Failure::Declined).decide(&Payment::Failed {
                amount: TWO,
                failure: Failure::Undeliverable
            }),
            Err(PaymentRefusal::NotCharging)
        );
    }

    #[test]
    fn evolve_authorized_on_absent_authorizes_the_amount() {
        assert_eq!(
            Payment::Absent.evolve(&PaymentEvent::Authorized { amount: TWO }),
            Payment::Authorized { amount: TWO }
        );
    }

    #[test]
    fn evolve_charge_requested_on_authorized_charges_the_requested_amount() {
        assert_eq!(
            Payment::Authorized { amount: TWO }.evolve(&PaymentEvent::ChargeRequested { amount: ONE }),
            Payment::Charging { amount: ONE }
        );
    }

    #[test]
    fn evolve_charged_on_charging_marks_the_amount_charged() {
        assert_eq!(
            Payment::Charging { amount: ONE }.evolve(&PaymentEvent::Charged),
            Payment::Charged { amount: ONE }
        );
    }

    #[test]
    fn evolve_failed_on_charging_keeps_the_amount_and_the_failure() {
        assert_eq!(
            Payment::Charging { amount: ONE }.evolve(&PaymentEvent::Failed {
                failure: Failure::Undeliverable
            }),
            Payment::Failed {
                amount: ONE,
                failure: Failure::Undeliverable
            }
        );
    }

    #[test]
    fn evolve_authorized_on_anything_but_absent_leaves_the_state_unchanged() {
        assert_eq!(
            Payment::Authorized { amount: TWO }.evolve(&PaymentEvent::Authorized { amount: ONE }),
            Payment::Authorized { amount: TWO }
        );
        assert_eq!(
            Payment::Charging { amount: TWO }.evolve(&PaymentEvent::Authorized { amount: ONE }),
            Payment::Charging { amount: TWO }
        );
        assert_eq!(
            Payment::Charged { amount: TWO }.evolve(&PaymentEvent::Authorized { amount: ONE }),
            Payment::Charged { amount: TWO }
        );
        assert_eq!(
            Payment::Failed {
                amount: TWO,
                failure: Failure::Declined
            }
            .evolve(&PaymentEvent::Authorized { amount: ONE }),
            Payment::Failed {
                amount: TWO,
                failure: Failure::Declined
            }
        );
    }

    #[test]
    fn evolve_charge_requested_on_anything_but_authorized_leaves_the_state_unchanged() {
        assert_eq!(Payment::Absent.evolve(&PaymentEvent::ChargeRequested { amount: ONE }), Payment::Absent);
        assert_eq!(
            Payment::Charging { amount: TWO }.evolve(&PaymentEvent::ChargeRequested { amount: ONE }),
            Payment::Charging { amount: TWO }
        );
        assert_eq!(
            Payment::Charged { amount: TWO }.evolve(&PaymentEvent::ChargeRequested { amount: ONE }),
            Payment::Charged { amount: TWO }
        );
        assert_eq!(
            Payment::Failed {
                amount: TWO,
                failure: Failure::Declined
            }
            .evolve(&PaymentEvent::ChargeRequested { amount: ONE }),
            Payment::Failed {
                amount: TWO,
                failure: Failure::Declined
            }
        );
    }

    #[test]
    fn evolve_charged_or_failed_on_anything_but_charging_leaves_the_state_unchanged() {
        assert_eq!(Payment::Absent.evolve(&PaymentEvent::Charged), Payment::Absent);
        assert_eq!(
            Payment::Authorized { amount: TWO }.evolve(&PaymentEvent::Charged),
            Payment::Authorized { amount: TWO }
        );
        assert_eq!(
            Payment::Charged { amount: TWO }.evolve(&PaymentEvent::Failed { failure: Failure::Declined }),
            Payment::Charged { amount: TWO }
        );
        assert_eq!(
            Payment::Failed {
                amount: TWO,
                failure: Failure::Declined
            }
            .evolve(&PaymentEvent::Failed {
                failure: Failure::Undeliverable
            }),
            Payment::Failed {
                amount: TWO,
                failure: Failure::Declined
            }
        );
    }
}
