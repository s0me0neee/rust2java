use std::collections::{BTreeMap, BTreeSet};
use std::ops::Bound::{Excluded, Included, Unbounded};

struct Timeline {
    events: BTreeMap<u32, Vec<String>>,
}

impl Timeline {
    fn new() -> Self {
        Timeline { events: BTreeMap::new() }
    }

    fn add(&mut self, t: u32, what: &str) {
        self.events.entry(t).or_insert_with(Vec::new).push(what.to_string());
    }

    fn between(&self, from: u32, to: u32) -> Vec<(u32, String)> {
        let mut out = Vec::new();
        for (t, evs) in self.events.range(from..to) {
            for e in evs {
                out.push((*t, e.clone()));
            }
        }
        out
    }

    fn next_after(&self, t: u32) -> Option<u32> {
        self.events.range((Excluded(t), Unbounded)).next().map(|(k, _)| *k)
    }

    fn last_before(&self, t: u32) -> Option<u32> {
        self.events.range(..t).next_back().map(|(k, _)| *k)
    }
}

fn main() {
    let mut tl = Timeline::new();
    tl.add(10, "boot");
    tl.add(25, "login");
    tl.add(25, "fetch");
    tl.add(40, "idle");
    tl.add(90, "shutdown");

    for (t, e) in tl.between(20, 50) {
        println!("{t:>3} {e}");
    }
    println!("after 25: {:?}", tl.next_after(25));
    println!("after 90: {:?}", tl.next_after(90));
    println!("before 40: {:?}", tl.last_before(40));
    println!("before 10: {:?}", tl.last_before(10));

    let first = tl.events.first_key_value().map(|(k, v)| (*k, v.len()));
    let last = tl.events.last_key_value().map(|(k, v)| (*k, v.len()));
    println!("first {:?} last {:?}", first, last);

    let mut primes: BTreeSet<u32> = [2, 3, 5, 7, 11, 13, 17, 19, 23, 29].into_iter().collect();
    let mid: Vec<u32> = primes.range((Included(7), Included(19))).copied().collect();
    println!("primes 7..=19: {:?}", mid);
    let small = primes.range(..10).count();
    println!("below 10: {small}");
    primes.retain(|p| p % 4 == 1);
    println!("4k+1: {:?}", primes);
    if let Some(p) = primes.pop_first() {
        println!("popped {p}, left {}", primes.len());
    }
    let tail = primes.split_off(&17);
    println!("head {:?} tail {:?}", primes, tail);

    let mut scores: BTreeMap<&str, i32> = BTreeMap::new();
    for (name, pts) in [("ann", 3), ("bob", 5), ("ann", 4), ("cy", 1), ("bob", -2)] {
        *scores.entry(name).or_default() += pts;
    }
    for (name, total) in &scores {
        println!("{name}: {total}");
    }
    let best = scores.iter().max_by_key(|(_, v)| **v).unwrap();
    println!("best {} with {}", best.0, best.1);
    scores.remove("cy");
    println!("{:?}", scores);
}
