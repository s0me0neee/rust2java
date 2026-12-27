use std::collections::BTreeMap;

use crate::model::{Ledger, Lot};

pub fn by_parity(lots: &[Lot]) -> BTreeMap<usize, usize> {
    let mut out = BTreeMap::new();
    for l in lots {
        *out.entry(l.id % 2).or_insert(0) += l.worth();
    }
    out
}

pub fn split(total: usize, ways: usize) -> (usize, usize) {
    (total / ways, total % ways)
}

pub fn running(ledger: &Ledger) -> Vec<usize> {
    ledger
        .lots
        .iter()
        .scan(0, |sum, l| {
            *sum += l.worth();
            Some(*sum)
        })
        .collect()
}
