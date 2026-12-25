pub mod memory;

use crate::model::{Priority, Task, TaskId};
use std::fmt;

#[derive(Debug)]
pub enum StoreError {
    NoSuchTask(TaskId),
    EmptyTitle,
    Cycle(Vec<TaskId>),
    Io(std::io::Error),
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoSuchTask(id) => write!(f, "no task {id}"),
            Self::EmptyTitle => write!(f, "a task needs a title"),
            Self::Cycle(ids) => {
                write!(f, "dependency cycle:")?;
                ids.iter().try_for_each(|id| write!(f, " {id}"))
            }
            Self::Io(e) => write!(f, "io: {e}"),
        }
    }
}

impl std::error::Error for StoreError {}

impl From<std::io::Error> for StoreError {
    fn from(e: std::io::Error) -> Self {
        StoreError::Io(e)
    }
}

pub trait Store {
    fn add(&mut self, title: String, priority: Priority, tags: Vec<String>) -> Result<TaskId, StoreError>;
    fn get_mut(&mut self, id: TaskId) -> Result<&mut Task, StoreError>;
    fn link(&mut self, task: TaskId, on: TaskId) -> Result<(), StoreError>;
    fn plan(&self) -> Result<Vec<TaskId>, StoreError>;
    fn iter(&self) -> Box<dyn Iterator<Item = &Task> + '_>;

    fn len(&self) -> usize {
        self.iter().count()
    }
}
