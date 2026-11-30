use serde::{Deserialize, Serialize};

use domain::{Claim, Command, Lifecycle, Never, Step, StepOf};

const TITLE_LIMIT: usize = 200;
const TITLE_STORED_LIMIT: usize = 200;
const _: () = assert!(TITLE_LIMIT <= TITLE_STORED_LIMIT);

pub const TITLES: &str = "task-title";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Title(String);

impl Title {
    /// When the trimmed text has between 1 and `TITLE_LIMIT` characters, `new` shall return it as a title.
    /// If the trimmed text is empty or longer than `TITLE_LIMIT`, then `new` shall return `None`.
    pub fn new(text: &str) -> Option<Title> {
        Title::within(text.trim(), TITLE_LIMIT)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    fn within(text: &str, limit: usize) -> Option<Title> {
        let length: usize = text.chars().count();
        (length > 0 && length <= limit).then(|| Title(text.to_string()))
    }
}

impl TryFrom<String> for Title {
    type Error = String;

    fn try_from(text: String) -> Result<Title, String> {
        Title::within(&text, TITLE_STORED_LIMIT).ok_or(text)
    }
}

impl From<Title> for String {
    fn from(title: Title) -> String {
        title.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Task {
    Absent,
    Open { title: Title },
    Done { title: Title },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum TaskEvent {
    Added { title: Title },
    Completed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskRefusal {
    AlreadyExists,
    TitleTaken,
    NotFound,
    AlreadyDone,
}

impl Lifecycle for Task {
    const NAME: &'static str = "task";
    type Event = TaskEvent;
    type Request = Never;
    type Refusal = TaskRefusal;

    fn initial() -> Task {
        Task::Absent
    }

    fn evolve(self, event: &TaskEvent) -> Task {
        match (self, event) {
            (Task::Absent, TaskEvent::Added { title }) => Task::Open { title: title.clone() },
            (Task::Open { title }, TaskEvent::Completed) => Task::Done { title },
            (state @ (Task::Open { .. } | Task::Done { .. }), TaskEvent::Added { .. }) => state,
            (state @ (Task::Absent | Task::Done { .. }), TaskEvent::Completed) => state,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddTask {
    pub title: Title,
}

impl Command for AddTask {
    type Reads = Task;

    /// While the task is `Absent`, when `AddTask` is decided, `decide` shall emit `Added` with the title and claim the title's lowercase form in `TITLES`, answered by `TitleTaken` when held.
    /// If the task is not `Absent`, then `decide` shall refuse with `AlreadyExists`.
    fn decide(self, state: &Task) -> Result<StepOf<Task>, TaskRefusal> {
        match state {
            Task::Absent => Ok(Step {
                claims: vec![Claim {
                    space: TITLES,
                    value: self.title.as_str().to_lowercase(),
                    taken: TaskRefusal::TitleTaken,
                }],
                events: vec![TaskEvent::Added { title: self.title }],
                requests: Vec::new(),
                deferred: Vec::new(),
            }),
            Task::Open { .. } | Task::Done { .. } => Err(TaskRefusal::AlreadyExists),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompleteTask;

impl Command for CompleteTask {
    type Reads = Task;

    /// While the task is `Open`, when `CompleteTask` is decided, `decide` shall emit `Completed`.
    /// If the task is `Absent`, then `decide` shall refuse with `NotFound`.
    /// If the task is `Done`, then `decide` shall refuse with `AlreadyDone`.
    fn decide(self, state: &Task) -> Result<StepOf<Task>, TaskRefusal> {
        match state {
            Task::Open { .. } => Ok(Step::events(vec![TaskEvent::Completed])),
            Task::Absent => Err(TaskRefusal::NotFound),
            Task::Done { .. } => Err(TaskRefusal::AlreadyDone),
        }
    }
}
