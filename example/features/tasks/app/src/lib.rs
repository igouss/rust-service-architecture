use app::{Answer, Application, Key, Loaded};
use domain::Id;
use ports::store::Store;
use ports::StoreError;
use tasks_domain::{AddTask, CompleteTask, Task, TaskRefusal};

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
    pub async fn add_task(&self, id: &Id<Task>, command: AddTask, key: &Key) -> Result<Answer<TaskRefusal>, StoreError> {
        self.application.handle(id, command, Some(key)).await
    }

    pub async fn complete_task(&self, id: &Id<Task>, key: Option<&Key>) -> Result<Answer<TaskRefusal>, StoreError> {
        self.application.handle(id, CompleteTask, key).await
    }

    pub async fn task(&self, id: &Id<Task>) -> Result<Loaded<Task>, StoreError> {
        self.application.load(id).await
    }
}
