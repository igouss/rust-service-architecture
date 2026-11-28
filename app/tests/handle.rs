use adapter_sqlite::Sqlite;
use app::{Answer, Application, Key, ATTEMPTS};
use domain::task::{AddTask, CompleteTask, Task, TaskRefusal, Title};
use domain::Id;
use ports::store::{Entry, EntryKind, RawCommit, RawCommitted, Store, StoredState};
use ports::{EntryId, Moment, StoreError, Version};

#[path = "support/conflicting.rs"]
mod conflicting;
#[path = "support/opened.rs"]
mod opened;

use conflicting::AlwaysConflicts;
use opened::opened;

type Handled = Result<Answer<TaskRefusal>, StoreError>;
type Ten<T> = (T, T, T, T, T, T, T, T, T, T);

struct Yielding<'a> {
    inner: &'a Sqlite,
}

impl Store for Yielding<'_> {
    async fn load(&self, lifecycle: &'static str, stream: &str) -> Result<Option<StoredState>, StoreError> {
        tokio::task::yield_now().await;
        self.inner.load(lifecycle, stream).await
    }

    async fn states(&self, lifecycle: &'static str) -> Result<Vec<(String, StoredState)>, StoreError> {
        tokio::task::yield_now().await;
        self.inner.states(lifecycle).await
    }

    async fn repeated(&self, key: &str) -> Result<Option<Version>, StoreError> {
        tokio::task::yield_now().await;
        self.inner.repeated(key).await
    }

    async fn commit(&self, commit: RawCommit) -> Result<RawCommitted, StoreError> {
        tokio::task::yield_now().await;
        self.inner.commit(commit).await
    }

    async fn claim(&self, lifecycle: &'static str, kind: EntryKind, limit: usize, now: Moment, until: Moment) -> Result<Vec<Entry>, StoreError> {
        tokio::task::yield_now().await;
        self.inner.claim(lifecycle, kind, limit, now, until).await
    }

    async fn done(&self, entry: EntryId) -> Result<(), StoreError> {
        tokio::task::yield_now().await;
        self.inner.done(entry).await
    }

    async fn failed(&self, entry: EntryId, again: Moment) -> Result<(), StoreError> {
        tokio::task::yield_now().await;
        self.inner.failed(entry, again).await
    }

    async fn park(&self, entry: EntryId, cause: &str) -> Result<(), StoreError> {
        tokio::task::yield_now().await;
        self.inner.park(entry, cause).await
    }
}

struct OtherCallerCommitsAfterTheCheck<'a> {
    inner: &'a Sqlite,
}

impl Store for OtherCallerCommitsAfterTheCheck<'_> {
    async fn load(&self, lifecycle: &'static str, stream: &str) -> Result<Option<StoredState>, StoreError> {
        self.inner.load(lifecycle, stream).await
    }

    async fn states(&self, lifecycle: &'static str) -> Result<Vec<(String, StoredState)>, StoreError> {
        self.inner.states(lifecycle).await
    }

    async fn repeated(&self, key: &str) -> Result<Option<Version>, StoreError> {
        let held: Option<Version> = self.inner.repeated(key).await?;
        let _landed: Handled = Application::new(self.inner.clone())
            .handle(&task("a"), add("Write"), Some(&Key::new("k")))
            .await;
        Ok(held)
    }

    async fn commit(&self, commit: RawCommit) -> Result<RawCommitted, StoreError> {
        self.inner.commit(commit).await
    }

    async fn claim(&self, lifecycle: &'static str, kind: EntryKind, limit: usize, now: Moment, until: Moment) -> Result<Vec<Entry>, StoreError> {
        self.inner.claim(lifecycle, kind, limit, now, until).await
    }

    async fn done(&self, entry: EntryId) -> Result<(), StoreError> {
        self.inner.done(entry).await
    }

    async fn failed(&self, entry: EntryId, again: Moment) -> Result<(), StoreError> {
        self.inner.failed(entry, again).await
    }

    async fn park(&self, entry: EntryId, cause: &str) -> Result<(), StoreError> {
        self.inner.park(entry, cause).await
    }
}

fn title(text: &str) -> Title {
    Title::new(text).unwrap_or_else(|| panic!("{text:?} is a title"))
}

fn add(text: &str) -> AddTask {
    AddTask { title: title(text) }
}

fn task(id: &str) -> Id<Task> {
    Id::new(id)
}

fn accepted(version: u64) -> Handled {
    Ok(Answer::Accepted(Version::new(version)))
}

fn refused(refusal: TaskRefusal) -> Handled {
    Ok(Answer::Refused(refusal))
}

fn count(answers: &[Handled], wanted: &Handled) -> usize {
    answers.iter().filter(|answer: &&Handled| *answer == wanted).count()
}

async fn loaded(store: &Sqlite, id: &str) -> (Version, Task) {
    let stored: StoredState = store
        .load("task", id)
        .await
        .unwrap_or_else(|error: StoreError| panic!("load of task {id} failed: {error:?}"))
        .unwrap_or_else(|| panic!("task {id} is stored"));
    let task: Task = serde_json::from_str(&stored.state).unwrap_or_else(|error: serde_json::Error| panic!("task {id} decodes: {error}"));
    (stored.version, task)
}

async fn task_events(store: &Sqlite) -> usize {
    let claimed: Vec<Entry> = store
        .claim("task", EntryKind::Event, 100, Moment::new(1_000_000), Moment::new(1_000_000))
        .await
        .unwrap_or_else(|error: StoreError| panic!("claim of task entries failed: {error:?}"));
    claimed.len()
}

#[tokio::test]
async fn accepted_command_commits_its_state_at_the_next_version() {
    let store: Sqlite = opened();
    let application: Application<Sqlite> = Application::new(store.clone());
    let answer: Handled = application.handle(&task("a"), add("Write"), None).await;
    assert_eq!(answer, accepted(1));
    assert_eq!(loaded(&store, "a").await, (Version::new(1), Task::Open { title: title("Write") }));
}

#[tokio::test]
async fn accepted_command_writes_its_events_to_the_outbox() {
    let store: Sqlite = opened();
    let application: Application<Sqlite> = Application::new(store.clone());
    let _answer: Handled = application.handle(&task("a"), add("Write"), None).await;
    assert_eq!(task_events(&store).await, 1);
}

#[tokio::test]
async fn refused_command_answers_its_refusal_and_writes_nothing() {
    let store: Sqlite = opened();
    let application: Application<Sqlite> = Application::new(store.clone());
    let answer: Handled = application.handle(&task("a"), CompleteTask, None).await;
    assert_eq!(answer, refused(TaskRefusal::NotFound));
    assert_eq!(store.load("task", "a").await, Ok(None));
    assert_eq!(task_events(&store).await, 0);
}

#[tokio::test]
async fn held_claim_answers_the_claims_refusal_and_writes_nothing() {
    let store: Sqlite = opened();
    let application: Application<Sqlite> = Application::new(store.clone());
    let first: Handled = application.handle(&task("a"), add("Write"), None).await;
    let second: Handled = application.handle(&task("b"), add("wRITE"), None).await;
    assert_eq!((first, second), (accepted(1), refused(TaskRefusal::TitleTaken)));
    assert_eq!(store.load("task", "b").await, Ok(None));
    assert_eq!(task_events(&store).await, 1);
}

#[tokio::test]
async fn repeat_under_the_same_key_answers_the_first_version_and_changes_nothing() {
    let store: Sqlite = opened();
    let application: Application<Sqlite> = Application::new(store.clone());
    let key: Key = Key::new("k");
    let first: Handled = application.handle(&task("a"), add("Write"), Some(&key)).await;
    let repeat: Handled = application.handle(&task("a"), CompleteTask, Some(&key)).await;
    assert_eq!((first, repeat), (accepted(1), accepted(1)));
    assert_eq!(loaded(&store, "a").await, (Version::new(1), Task::Open { title: title("Write") }));
    assert_eq!(task_events(&store).await, 1);
}

#[tokio::test]
async fn one_key_on_two_streams_is_two_requests() {
    let store: Sqlite = opened();
    let application: Application<Sqlite> = Application::new(store.clone());
    let key: Key = Key::new("k");
    let first: Handled = application.handle(&task("a"), add("Write"), Some(&key)).await;
    let other: Handled = application.handle(&task("b"), add("Read"), Some(&key)).await;
    assert_eq!((first, other), (accepted(1), accepted(1)));
    assert_eq!(loaded(&store, "b").await, (Version::new(1), Task::Open { title: title("Read") }));
}

#[tokio::test]
async fn repeat_under_the_same_key_answers_the_first_version_where_deciding_again_would_refuse() {
    let store: Sqlite = opened();
    let application: Application<Sqlite> = Application::new(store.clone());
    let key: Key = Key::new("k");
    let first: Handled = application.handle(&task("a"), add("Write"), Some(&key)).await;
    let repeat: Handled = application.handle(&task("a"), add("Write"), Some(&key)).await;
    assert_eq!((first, repeat), (accepted(1), accepted(1)));
    assert_eq!(task_events(&store).await, 1);
}

#[tokio::test]
async fn repeat_racing_the_first_commit_under_its_key_answers_the_first_version() {
    let store: Sqlite = opened();
    let key: Key = Key::new("k");
    let racing: Application<OtherCallerCommitsAfterTheCheck<'_>> = Application::new(OtherCallerCommitsAfterTheCheck { inner: &store });
    let repeat: Handled = racing.handle(&task("a"), add("Write"), Some(&key)).await;
    assert_eq!(repeat, accepted(1));
    assert_eq!(loaded(&store, "a").await, (Version::new(1), Task::Open { title: title("Write") }));
}

#[tokio::test]
async fn different_keys_are_not_repeats() {
    let store: Sqlite = opened();
    let application: Application<Sqlite> = Application::new(store.clone());
    let first: Handled = application.handle(&task("a"), add("Write"), Some(&Key::new("k1"))).await;
    let second: Handled = application.handle(&task("a"), CompleteTask, Some(&Key::new("k2"))).await;
    assert_eq!((first, second), (accepted(1), accepted(2)));
    assert_eq!(loaded(&store, "a").await, (Version::new(2), Task::Done { title: title("Write") }));
}

#[tokio::test]
async fn concurrent_commands_on_different_streams_are_each_accepted() {
    let store: Sqlite = opened();
    let yielding: Application<Yielding<'_>> = Application::new(Yielding { inner: &store });
    let ids: Ten<Id<Task>> = (
        task("t0"),
        task("t1"),
        task("t2"),
        task("t3"),
        task("t4"),
        task("t5"),
        task("t6"),
        task("t7"),
        task("t8"),
        task("t9"),
    );
    let answers: Ten<Handled> = tokio::join!(
        yielding.handle(&ids.0, add("zero"), None),
        yielding.handle(&ids.1, add("one"), None),
        yielding.handle(&ids.2, add("two"), None),
        yielding.handle(&ids.3, add("three"), None),
        yielding.handle(&ids.4, add("four"), None),
        yielding.handle(&ids.5, add("five"), None),
        yielding.handle(&ids.6, add("six"), None),
        yielding.handle(&ids.7, add("seven"), None),
        yielding.handle(&ids.8, add("eight"), None),
        yielding.handle(&ids.9, add("nine"), None),
    );
    assert_eq!(
        answers,
        (
            accepted(1),
            accepted(1),
            accepted(1),
            accepted(1),
            accepted(1),
            accepted(1),
            accepted(1),
            accepted(1),
            accepted(1),
            accepted(1)
        )
    );
    assert_eq!(task_events(&store).await, 10);
}

#[tokio::test]
async fn concurrent_commands_on_one_stream_are_decided_again_after_a_conflict_and_applied_once() {
    let store: Sqlite = opened();
    let application: Application<Sqlite> = Application::new(store.clone());
    let _added: Handled = application.handle(&task("a"), add("Write"), None).await;
    let yielding: Application<Yielding<'_>> = Application::new(Yielding { inner: &store });
    let id: Id<Task> = task("a");
    let answers: Ten<Handled> = tokio::join!(
        yielding.handle(&id, CompleteTask, None),
        yielding.handle(&id, CompleteTask, None),
        yielding.handle(&id, CompleteTask, None),
        yielding.handle(&id, CompleteTask, None),
        yielding.handle(&id, CompleteTask, None),
        yielding.handle(&id, CompleteTask, None),
        yielding.handle(&id, CompleteTask, None),
        yielding.handle(&id, CompleteTask, None),
        yielding.handle(&id, CompleteTask, None),
        yielding.handle(&id, CompleteTask, None),
    );
    let all: [Handled; 10] = [
        answers.0, answers.1, answers.2, answers.3, answers.4, answers.5, answers.6, answers.7, answers.8, answers.9,
    ];
    assert_eq!((count(&all, &accepted(2)), count(&all, &refused(TaskRefusal::AlreadyDone))), (1, 9));
    assert_eq!(loaded(&store, "a").await, (Version::new(2), Task::Done { title: title("Write") }));
    assert_eq!(task_events(&store).await, 2);
}

#[tokio::test]
async fn conflict_past_the_bound_answers_contended() {
    let store: Sqlite = opened();
    let conflicting: Application<AlwaysConflicts<'_>> = Application::new(AlwaysConflicts { inner: &store });
    let answer: Handled = conflicting.handle(&task("a"), add("Write"), None).await;
    assert_eq!(
        answer,
        Err(StoreError::Contended {
            lifecycle: "task",
            attempts: ATTEMPTS
        })
    );
}
