use domain::payment::{Payment, PaymentEvent};
use domain::shipment::{Ship, Shipment, ShipmentRefusal};
use domain::Id;
use ports::store::Store;
use ports::{Consumer, EntryId, StoreError};

use crate::{stored, Answer, Application, Key, Loaded};

pub struct ShipWhenCharged<K> {
    pub application: Application<K>,
}

impl<K: Store> Consumer<Payment> for ShipWhenCharged<K> {
    async fn consume(&self, entry: EntryId, stream: &Id<Payment>, event: &PaymentEvent) -> Result<(), StoreError> {
        match event {
            PaymentEvent::Charged => {
                let shipment: Id<Shipment> = shipment_of(stream);
                self.application
                    .handle(&shipment, Ship, Some(&Key::of(entry)))
                    .await
                    .map(|_answer: Answer<ShipmentRefusal>| ())
            }
            PaymentEvent::Authorized { .. } | PaymentEvent::ChargeRequested { .. } | PaymentEvent::Failed { .. } => Ok(()),
        }
    }
}

impl<K: Store> Application<K> {
    pub async fn shipment(&self, id: &Id<Shipment>) -> Result<Loaded<Shipment>, StoreError> {
        stored::load(self.store.as_ref(), id).await
    }
}

pub fn shipment_of(payment: &Id<Payment>) -> Id<Shipment> {
    Id::new(payment.as_str())
}
