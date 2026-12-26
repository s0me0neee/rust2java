mod combine;
mod select;

use crate::record::Record;
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum StageError {
    UnknownStage(String),
    BadArgument { stage: &'static str, argument: String },
    Rejected { record: String, reason: String },
}

impl fmt::Display for StageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownStage(s) => write!(f, "unknown stage {s}"),
            Self::BadArgument { stage, argument } => write!(f, "{stage} does not accept {argument:?}"),
            Self::Rejected { record, reason } => write!(f, "record {record} {reason}"),
        }
    }
}

pub trait Stage {
    fn name(&self) -> &'static str;
    fn run(&mut self, records: Vec<Record>) -> Result<Vec<Record>, StageError>;
}

pub struct Mapper<F> {
    name: &'static str,
    f: F,
}

impl<F> Stage for Mapper<F>
where
    F: FnMut(Record) -> Record,
{
    fn name(&self) -> &'static str {
        self.name
    }
    fn run(&mut self, records: Vec<Record>) -> Result<Vec<Record>, StageError> {
        Ok(records.into_iter().map(&mut self.f).collect())
    }
}

pub fn build(kind: &str, argument: &str) -> Result<Box<dyn Stage>, StageError> {
    let bad = |stage| StageError::BadArgument { stage, argument: argument.to_string() };
    Ok(match kind {
        "scale" => {
            let factor: f64 = argument.parse().map_err(|_| bad("scale"))?;
            Box::new(Mapper { name: "scale", f: move |r: Record| Record { value: r.value * factor, ..r } })
        }
        "filter" => Box::new(select::Filter::parse(argument).ok_or_else(|| bad("filter"))?),
        "limit" => Box::new(select::Limit(argument.parse().map_err(|_| bad("limit"))?)),
        "require" => Box::new(select::Require),
        "sort" => Box::new(combine::Sort::parse(argument).ok_or(bad("sort"))?),
        "merge" if argument == "name" => Box::new(combine::Merge::default()),
        "explode" => Box::new(combine::Explode),
        other => return Err(StageError::UnknownStage(other.to_string())),
    })
}
