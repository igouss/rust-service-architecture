use serde::{Deserialize, Serialize};

use crate::{Command, Lifecycle, Never, Step, StepOf};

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

#[cfg(test)]
mod tests {
    use super::{Ship, Shipment, ShipmentEvent, ShipmentRefusal};
    use crate::{Command, Lifecycle, Step};

    #[test]
    fn ship_while_absent_emits_shipped() {
        assert_eq!(Ship.decide(&Shipment::Absent), Ok(Step::events(vec![ShipmentEvent::Shipped])));
    }

    #[test]
    fn ship_when_shipped_refuses_with_already_shipped() {
        assert_eq!(Ship.decide(&Shipment::Shipped), Err(ShipmentRefusal::AlreadyShipped));
    }

    #[test]
    fn evolve_shipped_on_absent_ships() {
        assert_eq!(Shipment::Absent.evolve(&ShipmentEvent::Shipped), Shipment::Shipped);
    }

    #[test]
    fn evolve_shipped_on_shipped_leaves_the_state_unchanged() {
        assert_eq!(Shipment::Shipped.evolve(&ShipmentEvent::Shipped), Shipment::Shipped);
    }
}
