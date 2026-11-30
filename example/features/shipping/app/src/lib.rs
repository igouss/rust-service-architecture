use app::{Application, Loaded, Retry};
use domain::Id;
use ports::store::Store;
use ports::{Moment, StoreError};
use shipping_domain::{ShipWhenCharged, Shipment};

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
        self.application.consume::<ShipWhenCharged>(limit, retry, now).await
    }
}
