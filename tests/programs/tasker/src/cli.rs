use crate::model::{Priority, Status, Task, TaskId};
use std::fmt;
use std::str::FromStr;

#[derive(Debug, PartialEq)]
pub enum Command {
    Add { title: String, priority: Priority, tags: Vec<String> },
    Done(TaskId),
    Depends { task: TaskId, on: TaskId },
    Tag(TaskId, String),
    List(Filter),
    Plan,
    Quit,
}

#[derive(Debug, PartialEq, Default)]
pub struct Filter {
    pub tag: Option<String>,
    pub at_least: Option<Priority>,
    pub open_only: bool,
}

#[derive(Debug)]
pub enum CliError {
    Empty,
    Unknown(String),
    Usage(&'static str),
    Value(String),
}

impl fmt::Display for CliError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CliError::Empty => write!(f, "empty command"),
            CliError::Unknown(c) => write!(f, "unknown command {c}"),
            CliError::Usage(u) => write!(f, "usage: {u}"),
            CliError::Value(v) => write!(f, "{v}"),
        }
    }
}

impl From<String> for CliError {
    fn from(s: String) -> Self {
        CliError::Value(s)
    }
}

impl Filter {
    pub fn matches(&self, task: &Task) -> bool {
        self.tag.as_ref().is_none_or(|t| task.tags.contains(t))
            && self.at_least.is_none_or(|p| task.priority >= p)
            && !(self.open_only && task.status == Status::Done)
    }
}

impl FromStr for Command {
    type Err = CliError;

    fn from_str(line: &str) -> Result<Self, CliError> {
        let mut words = line.split_whitespace();
        let name = words.next().ok_or(CliError::Empty)?;
        let rest: Vec<&str> = words.collect();
        match (name, rest.as_slice()) {
            ("add", [_, ..]) => {
                let mut priority = Priority::default();
                let mut tags = Vec::new();
                let mut title = Vec::new();
                for word in &rest {
                    match word.split_at(1) {
                        ("+", tag) => tags.push(tag.to_lowercase()),
                        ("!", level) => priority = level.chars().next().ok_or(CliError::Usage("!l, !n or !h"))?.try_into()?,
                        _ => title.push(*word),
                    }
                }
                Ok(Command::Add { title: title.join(" "), priority, tags })
            }
            ("add", []) => Err(CliError::Usage("add TITLE [+tag] [!p]")),
            ("done", [id]) => Ok(Command::Done(id.parse()?)),
            ("after", [task, on]) => Ok(Command::Depends { task: task.parse()?, on: on.parse()? }),
            ("tag", &[id, tag]) => Ok(Command::Tag(id.parse()?, tag.to_string())),
            ("list", args) => {
                let mut filter = Filter::default();
                for arg in args {
                    if let Some(tag) = arg.strip_prefix('+') {
                        filter.tag = Some(tag.to_owned());
                    } else if let Some(p) = arg.strip_prefix('!') {
                        filter.at_least = Some(Priority::try_from(p.chars().next().unwrap_or('?'))?);
                    } else if *arg == "open" {
                        filter.open_only = true;
                    } else {
                        return Err(CliError::Usage("list [+tag] [!p] [open]"));
                    }
                }
                Ok(Command::List(filter))
            }
            ("plan", _) => Ok(Command::Plan),
            ("quit" | "exit", _) => Ok(Command::Quit),
            (other, _) => Err(CliError::Unknown(other.to_string())),
        }
    }
}
