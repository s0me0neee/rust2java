use crate::record::Record;
use std::collections::BTreeMap;
use std::fmt;

#[derive(Debug, Default)]
pub struct Report {
    count: usize,
    total: f64,
    tags: BTreeMap<String, usize>,
}

impl<'a> FromIterator<&'a Record> for Report {
    fn from_iter<I: IntoIterator<Item = &'a Record>>(records: I) -> Self {
        let mut report = Report::default();
        report.extend(records);
        report
    }
}

impl<'a> Extend<&'a Record> for Report {
    fn extend<I: IntoIterator<Item = &'a Record>>(&mut self, records: I) {
        for r in records {
            self.count += 1;
            self.total += r.value;
            for tag in &r.tags {
                *self.tags.entry(tag.clone()).or_default() += 1;
            }
        }
    }
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mean = if self.count == 0 { 0.0 } else { self.total / self.count as f64 };
        write!(f, "{} records, mean {:.3}", self.count, mean)?;
        let mut tags: Vec<_> = self.tags.iter().collect();
        tags.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
        for (i, (tag, n)) in tags.into_iter().enumerate() {
            write!(f, "{}{tag}:{n}", if i == 0 { ", tags " } else { " " })?;
        }
        Ok(())
    }
}
