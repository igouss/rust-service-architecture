use domain::task::Task;
use domain::Id;
use ports::store::Store;
use ports::StoreError;

use crate::{stored, Application, Loaded};

impl<K: Store> Application<K> {
    pub async fn tasks(&self) -> Result<Vec<(Id<Task>, Loaded<Task>)>, StoreError> {
        stored::states::<Task, K>(self.store.as_ref()).await
    }
}
