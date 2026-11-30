use app::{Answer, Application, Key, Loaded, Retry};
use domain::Id;
use payments_domain::{Charge, ChargeReply, Payment, PaymentRefusal, PaymentRequest, Settle};
use ports::store::Store;
use ports::{Gateway, Moment, StoreError};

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
    pub async fn charge(&self, id: &Id<Payment>, command: Charge, key: &Key) -> Result<Answer<PaymentRefusal>, StoreError> {
        self.application.handle(id, command, Some(key)).await
    }

    pub async fn payment(&self, id: &Id<Payment>) -> Result<Loaded<Payment>, StoreError> {
        self.application.load(id).await
    }

    pub async fn relay_charges<G: Gateway<PaymentRequest, Reply = ChargeReply>>(
        &self,
        gateway: &G,
        limit: usize,
        retry: &Retry,
        clock: fn() -> Moment,
    ) -> Result<usize, StoreError> {
        self.application.relay::<Settle, G>(gateway, limit, retry, clock).await
    }
}
