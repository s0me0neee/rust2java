use std::collections::BTreeSet;
use std::fmt;
use std::str::FromStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TaskId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum Priority {
    Low = 1,
    #[default]
    Normal = 5,
    High = 10,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Status {
    Open,
    Blocked { by: Vec<TaskId> },
    Done,
}

#[derive(Debug, Clone)]
pub struct Task {
    pub id: TaskId,
    pub title: String,
    pub priority: Priority,
    pub tags: BTreeSet<String>,
    pub status: Status,
}

impl Task {
    pub fn complete(&mut self) -> bool {
        let old = std::mem::replace(&mut self.status, Status::Done);
        old != Status::Done
    }
}

impl fmt::Display for TaskId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "T{:03}", self.0)
    }
}

impl FromStr for TaskId {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        s.trim_start_matches(['T', '#']).parse().map(TaskId).map_err(|e| format!("bad id {s:?}: {e}"))
    }
}

impl TryFrom<char> for Priority {
    type Error = String;
    fn try_from(c: char) -> Result<Self, Self::Error> {
        match c.to_ascii_lowercase() {
            'l' => Ok(Priority::Low),
            'n' => Ok(Priority::Normal),
            'h' => Ok(Priority::High),
            other => Err(format!("bad priority {other}")),
        }
    }
}

impl fmt::Display for Task {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mark = match &self.status {
            Status::Open => ' ',
            Status::Blocked { .. } => '~',
            Status::Done => 'x',
        };
        write!(f, "[{mark}] {} {:<14} p{:<2}", self.id, self.title, self.priority as i32)?;
        if !self.tags.is_empty() {
            let tags: Vec<&str> = self.tags.iter().map(|t| t.as_ref()).collect();
            write!(f, " +{}", tags.join(" +"))?;
        }
        if let Status::Blocked { by } = &self.status {
            write!(f, " (waiting for {})", by.iter().map(TaskId::to_string).collect::<Vec<_>>().join(" "))?;
        }
        Ok(())
    }
}
