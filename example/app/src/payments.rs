use domain::payment::Payment;
use domain::Id;
use ports::store::Store;
use ports::StoreError;

use crate::{stored, Application, Loaded};

impl<K: Store> Application<K> {
    pub async fn payment(&self, id: &Id<Payment>) -> Result<Loaded<Payment>, StoreError> {
        stored::load(self.store.as_ref(), id).await
    }
}
