use std::cmp::{Ordering, Reverse};
use std::collections::BinaryHeap;

#[derive(Debug, PartialEq, Eq)]
struct Task {
    priority: u32,
    id: u32,
    name: String,
}

impl Ord for Task {
    fn cmp(&self, other: &Self) -> Ordering {
        self.priority
            .cmp(&other.priority)
            .then_with(|| other.id.cmp(&self.id))
    }
}

impl PartialOrd for Task {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Version(u32, u32, u32);

fn main() {
    let mut heap = BinaryHeap::new();
    let specs = [(2, "write docs"), (5, "fix crash"), (2, "refactor"), (9, "deploy"), (5, "review")];
    for (i, (p, n)) in specs.iter().enumerate() {
        heap.push(Task { priority: *p, id: i as u32, name: n.to_string() });
    }
    println!("peek: {:?}", heap.peek().map(|t| &t.name));
    while let Some(t) = heap.pop() {
        println!("run #{} p{} {}", t.id, t.priority, t.name);
    }

    // Min-heap of (time, job) with Reverse.
    let mut events = BinaryHeap::new();
    for (t, job) in [(30, 'c'), (10, 'a'), (20, 'b'), (10, 'z')] {
        events.push(Reverse((t, job)));
    }
    let order: Vec<String> = std::iter::from_fn(|| events.pop())
        .map(|Reverse((t, j))| format!("{}@{}", j, t))
        .collect();
    println!("{}", order.join(" "));

    let mut versions = vec![Version(1, 2, 3), Version(1, 10, 0), Version(0, 9, 9), Version(1, 2, 0)];
    versions.sort();
    println!("{:?}", versions);
    println!("max {:?}", versions.iter().max());
    println!("cmp {:?}", Version(2, 0, 0).cmp(&Version(1, 99, 99)));
    let newest = versions.iter().copied().filter(|v| v.0 == 1).max_by_key(|v| (v.1, v.2));
    println!("newest 1.x {:?}", newest);
}
