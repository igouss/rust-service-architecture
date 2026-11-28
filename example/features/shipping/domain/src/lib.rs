use serde::{Deserialize, Serialize};

use domain::{Command, Lifecycle, Never, Step, StepOf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Shipment {
    Absent,
    Shipped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShipmentEvent {
    Shipped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShipmentRefusal {
    AlreadyShipped,
}

impl Lifecycle for Shipment {
    const NAME: &'static str = "shipment";
    type Event = ShipmentEvent;
    type Request = Never;
    type Refusal = ShipmentRefusal;

    fn initial() -> Shipment {
        Shipment::Absent
    }

    fn evolve(self, event: &ShipmentEvent) -> Shipment {
        match (self, event) {
            (Shipment::Absent | Shipment::Shipped, ShipmentEvent::Shipped) => Shipment::Shipped,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ship;

impl Command for Ship {
    type Reads = Shipment;

    /// While the shipment is `Absent`, when `Ship` is decided, `decide` shall emit `Shipped`.
    /// If the shipment is `Shipped`, then `decide` shall refuse with `AlreadyShipped`.
    fn decide(self, state: &Shipment) -> Result<StepOf<Shipment>, ShipmentRefusal> {
        match state {
            Shipment::Absent => Ok(Step::events(vec![ShipmentEvent::Shipped])),
            Shipment::Shipped => Err(ShipmentRefusal::AlreadyShipped),
        }
    }
}
