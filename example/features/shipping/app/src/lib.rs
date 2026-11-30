use app::{Answer, Application, Key, Loaded, Retry};
use domain::Id;
use payments_domain::{Payment, PaymentEvent};
use ports::store::Store;
use ports::{Consumer, EntryId, Moment, StoreError};
use shipping_domain::{Ship, Shipment, ShipmentRefusal};

pub struct UseCase<K> {
    application: Application<K>,
}

impl<K> Clone for UseCase<K> {
    fn clone(&self) -> UseCase<K> {
        UseCase {
            application: self.application.clone(),
        }
    }
}

impl<K> UseCase<K> {
    pub fn new(application: Application<K>) -> UseCase<K> {
        UseCase { application }
    }
}

impl<K: Store> UseCase<K> {
    pub async fn shipment(&self, id: &Id<Shipment>) -> Result<Loaded<Shipment>, StoreError> {
        self.application.load(id).await
    }

    pub async fn ship_charged(&self, limit: usize, retry: &Retry, now: Moment) -> Result<usize, StoreError> {
        let consumer: ShipWhenCharged<K> = ShipWhenCharged {
            application: self.application.clone(),
        };
        self.application.consume::<Payment, ShipWhenCharged<K>>(&consumer, limit, retry, now).await
    }
}

struct ShipWhenCharged<K> {
    application: Application<K>,
}

impl<K: Store> Consumer<Payment> for ShipWhenCharged<K> {
    const NAME: &'static str = "ship-when-charged";

    async fn consume(&self, entry: EntryId, stream: &Id<Payment>, event: &PaymentEvent) -> Result<(), StoreError> {
        match event {
            PaymentEvent::Charged => {
                let shipment: Id<Shipment> = shipment_of(stream);
                self.application
                    .handle(&shipment, Ship, Some(&Key::of(Self::NAME, entry)))
                    .await
                    .map(|_answer: Answer<ShipmentRefusal>| ())
            }
            PaymentEvent::ChargeRequested { .. } | PaymentEvent::Failed => Ok(()),
        }
    }
}

fn shipment_of(payment: &Id<Payment>) -> Id<Shipment> {
    Id::new(payment.as_str())
}
