use domain::task::Task;
use domain::Id;
use ports::store::Store;
use ports::StoreError;

use crate::{stored, Application, Loaded};

impl<K: Store> Application<K> {
    pub async fn task(&self, id: &Id<Task>) -> Result<Loaded<Task>, StoreError> {
        stored::load(self.store.as_ref(), id).await
    }
}
