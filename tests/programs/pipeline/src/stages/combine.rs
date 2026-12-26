use super::{Stage, StageError};
use crate::record::Record;
use std::collections::hash_map::Entry;
use std::collections::HashMap;

#[derive(Clone, Copy)]
enum Key {
    Name,
    Value,
}

pub struct Sort {
    key: Key,
    descending: bool,
}

impl Sort {
    pub fn parse(text: &str) -> Option<Self> {
        let (field, order) = text.split_once(' ').unwrap_or((text, "asc"));
        let key = match field {
            "name" => Key::Name,
            "value" => Key::Value,
            _ => return None,
        };
        Some(Sort { key, descending: order == "desc" })
    }
}

impl Stage for Sort {
    fn name(&self) -> &'static str {
        "sort"
    }
    fn run(&mut self, mut records: Vec<Record>) -> Result<Vec<Record>, StageError> {
        let Sort { key, descending } = *self;
        records.sort_by(|a, b| {
            let (a, b) = if descending { (b, a) } else { (a, b) };
            match key {
                Key::Name => a.name.cmp(&b.name),
                Key::Value => a.value.total_cmp(&b.value),
            }
        });
        Ok(records)
    }
}

#[derive(Default)]
pub struct Merge {
    seen: HashMap<String, usize>,
}

impl Stage for Merge {
    fn name(&self) -> &'static str {
        "merge"
    }
    fn run(&mut self, records: Vec<Record>) -> Result<Vec<Record>, StageError> {
        let mut out: Vec<Record> = Vec::new();
        for r in records {
            match self.seen.entry(r.name.clone()) {
                Entry::Occupied(e) => {
                    let first = &mut out[*e.get()];
                    first.value += r.value;
                    first.tags.extend(r.tags);
                }
                Entry::Vacant(e) => {
                    e.insert(out.len());
                    out.push(r);
                }
            }
        }
        self.seen.clear();
        Ok(out)
    }
}

pub struct Explode;

impl Stage for Explode {
    fn name(&self) -> &'static str {
        "explode"
    }
    fn run(&mut self, records: Vec<Record>) -> Result<Vec<Record>, StageError> {
        Ok(records
            .into_iter()
            .flat_map(|r| {
                let Record { name, value, tags } = r;
                tags.into_iter().map(move |t| Record::new(&format!("{t}/{name}"), value).with_tags(&[&t]))
            })
            .collect())
    }
}
