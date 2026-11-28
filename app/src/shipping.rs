use domain::payment::{Payment, PaymentEvent};
use domain::shipment::{Ship, Shipment, ShipmentRefusal};
use domain::Id;
use ports::store::Store;
use ports::{Consumer, EntryId, Key, StoreError};

use crate::Answer;

pub struct ShipWhenCharged<'a, K> {
    pub store: &'a K,
}

impl<K: Store> Consumer<Payment> for ShipWhenCharged<'_, K> {
    async fn consume(&self, entry: EntryId, stream: &Id<Payment>, event: &PaymentEvent) -> Result<(), StoreError> {
        match event {
            PaymentEvent::Charged => {
                let shipment: Id<Shipment> = shipment_of(stream);
                crate::handle(self.store, &shipment, Ship, Some(&Key::of(entry)))
                    .await
                    .map(|_answer: Answer<ShipmentRefusal>| ())
            }
            PaymentEvent::Authorized { .. } | PaymentEvent::ChargeRequested { .. } | PaymentEvent::Failed { .. } => Ok(()),
        }
    }
}

pub fn shipment_of(payment: &Id<Payment>) -> Id<Shipment> {
    Id::new(payment.as_str())
}
