use serde::{Deserialize, Serialize};

use crate::{Claim, Command, Lifecycle, Never, Step, StepOf};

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

#[cfg(test)]
mod tests {
    use super::{AddTask, CompleteTask, Task, TaskEvent, TaskRefusal, Title, TITLES};
    use crate::{Claim, Command, Lifecycle, Step};

    fn title(text: &str) -> Title {
        Title(text.to_string())
    }

    #[test]
    fn title_new_returns_trimmed_text_of_one_to_limit_characters() {
        assert_eq!(Title::new("  a  ").as_ref().map(Title::as_str), Some("a"));
        assert_eq!(Title::new(&"é".repeat(200)).as_ref().map(Title::as_str), Some("é".repeat(200).as_str()));
    }

    #[test]
    fn title_new_returns_none_for_empty_or_over_limit_text() {
        assert_eq!(Title::new(""), None);
        assert_eq!(Title::new("   "), None);
        assert_eq!(Title::new(&"a".repeat(201)), None);
    }

    #[test]
    fn add_task_while_absent_emits_added_and_claims_the_lowercase_title() {
        assert_eq!(
            AddTask { title: title("Buy Milk") }.decide(&Task::Absent),
            Ok(Step {
                events: vec![TaskEvent::Added { title: title("Buy Milk") }],
                requests: Vec::new(),
                claims: vec![Claim {
                    space: TITLES,
                    value: "buy milk".to_string(),
                    taken: TaskRefusal::TitleTaken,
                }],
            })
        );
    }

    #[test]
    fn add_task_when_not_absent_refuses_with_already_exists() {
        assert_eq!(
            AddTask { title: title("b") }.decide(&Task::Open { title: title("a") }),
            Err(TaskRefusal::AlreadyExists)
        );
        assert_eq!(
            AddTask { title: title("b") }.decide(&Task::Done { title: title("a") }),
            Err(TaskRefusal::AlreadyExists)
        );
    }

    #[test]
    fn complete_task_while_open_emits_completed() {
        assert_eq!(
            CompleteTask.decide(&Task::Open { title: title("a") }),
            Ok(Step::events(vec![TaskEvent::Completed]))
        );
    }

    #[test]
    fn complete_task_when_absent_refuses_with_not_found() {
        assert_eq!(CompleteTask.decide(&Task::Absent), Err(TaskRefusal::NotFound));
    }

    #[test]
    fn complete_task_when_done_refuses_with_already_done() {
        assert_eq!(CompleteTask.decide(&Task::Done { title: title("a") }), Err(TaskRefusal::AlreadyDone));
    }

    #[test]
    fn evolve_added_on_absent_opens_the_task() {
        assert_eq!(Task::Absent.evolve(&TaskEvent::Added { title: title("a") }), Task::Open { title: title("a") });
    }

    #[test]
    fn evolve_completed_on_open_marks_the_task_done() {
        assert_eq!(Task::Open { title: title("a") }.evolve(&TaskEvent::Completed), Task::Done { title: title("a") });
    }

    #[test]
    fn evolve_added_on_open_or_done_leaves_the_state_unchanged() {
        assert_eq!(
            Task::Open { title: title("a") }.evolve(&TaskEvent::Added { title: title("b") }),
            Task::Open { title: title("a") }
        );
        assert_eq!(
            Task::Done { title: title("a") }.evolve(&TaskEvent::Added { title: title("b") }),
            Task::Done { title: title("a") }
        );
    }

    #[test]
    fn evolve_completed_on_absent_or_done_leaves_the_state_unchanged() {
        assert_eq!(Task::Absent.evolve(&TaskEvent::Completed), Task::Absent);
        assert_eq!(Task::Done { title: title("a") }.evolve(&TaskEvent::Completed), Task::Done { title: title("a") });
    }
}
