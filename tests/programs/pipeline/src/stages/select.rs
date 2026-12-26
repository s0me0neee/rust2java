use super::{Stage, StageError};
use crate::record::Record;

enum Test {
    Above(f64),
    Below(f64),
}

pub struct Filter {
    test: Test,
}

impl Filter {
    pub fn parse(text: &str) -> Option<Filter> {
        let mut parts = text.split(' ');
        let (field, op, number) = (parts.next()?, parts.next()?, parts.next()?);
        if field != "value" {
            return None;
        }
        let number = number.parse().ok()?;
        let test = match op {
            ">" => Test::Above(number),
            "<" => Test::Below(number),
            _ => None?,
        };
        Some(Filter { test })
    }
}

impl Stage for Filter {
    fn name(&self) -> &'static str {
        "filter"
    }
    fn run(&mut self, mut records: Vec<Record>) -> Result<Vec<Record>, StageError> {
        records.retain(|r| match self.test {
            Test::Above(n) => r.value > n,
            Test::Below(n) => r.value < n,
        });
        Ok(records)
    }
}

pub struct Limit(pub usize);

impl Stage for Limit {
    fn name(&self) -> &'static str {
        "limit"
    }
    fn run(&mut self, records: Vec<Record>) -> Result<Vec<Record>, StageError> {
        Ok(records.into_iter().take(self.0).collect())
    }
}

pub struct Require;

impl Stage for Require {
    fn name(&self) -> &'static str {
        "require"
    }
    fn run(&mut self, records: Vec<Record>) -> Result<Vec<Record>, StageError> {
        match records.iter().find(|r| r.tags.is_empty()) {
            Some(r) => Err(StageError::Rejected { record: r.name.clone(), reason: "has no tags".into() }),
            None => Ok(records),
        }
    }
}
