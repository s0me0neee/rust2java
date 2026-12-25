use crate::model::{Item, Status};
use std::fmt;

pub trait Render {
    fn render(&self) -> String;
}

fn pad(s: &str) -> String {
    format!("[{s}]")
}

impl Render for Item {
    fn render(&self) -> String {
        pad(&self.name)
    }
}

impl fmt::Display for Item {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}x{}", self.qty, self.name)
    }
}

impl Render for Status {
    fn render(&self) -> String {
        match self {
            Status::Open => pad("open"),
            Status::Done(n) => pad(&format!("done {n}")),
        }
    }
}

impl PartialEq for Status {
    fn eq(&self, other: &Self) -> bool {
        matches!(
            (self, other),
            (Status::Open, Status::Open) | (Status::Done(_), Status::Done(_))
        )
    }
}
