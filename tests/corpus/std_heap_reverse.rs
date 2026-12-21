use std::cmp::{Ordering, Reverse};
use std::collections::BinaryHeap;

#[derive(Debug, PartialEq, Eq)]
struct Job {
    priority: u8,
    name: String,
    seq: u32,
}

impl Ord for Job {
    fn cmp(&self, other: &Self) -> Ordering {
        self.priority
            .cmp(&other.priority)
            .then_with(|| other.seq.cmp(&self.seq))
    }
}

impl PartialOrd for Job {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

fn k_smallest(xs: &[i64], k: usize) -> Vec<i64> {
    let mut heap = BinaryHeap::new();
    for &x in xs {
        heap.push(x);
        if heap.len() > k {
            heap.pop();
        }
    }
    let mut v = heap.into_vec();
    v.sort();
    v
}

fn merge_sorted(lists: Vec<Vec<i32>>) -> Vec<i32> {
    let mut heap = BinaryHeap::new();
    for (i, l) in lists.iter().enumerate() {
        if let Some(&first) = l.first() {
            heap.push(Reverse((first, i, 0usize)));
        }
    }
    let mut out = Vec::new();
    while let Some(Reverse((v, li, idx))) = heap.pop() {
        out.push(v);
        if let Some(&next) = lists[li].get(idx + 1) {
            heap.push(Reverse((next, li, idx + 1)));
        }
    }
    out
}

fn main() {
    let mut q = BinaryHeap::new();
    let mut seq = 0;
    for (p, n) in [(2, "write"), (5, "page"), (2, "read"), (9, "panic"), (5, "alert")] {
        q.push(Job { priority: p, name: n.to_string(), seq });
        seq += 1;
    }
    println!("peek: {}", q.peek().map(|j| j.name.as_str()).unwrap_or("-"));
    while let Some(job) = q.pop() {
        println!("{} (p{}, #{})", job.name, job.priority, job.seq);
    }

    println!("{:?}", k_smallest(&[9, -3, 14, 0, 7, -8, 2], 3));
    println!("{:?}", merge_sorted(vec![vec![1, 4, 9], vec![2, 3, 10, 11], vec![], vec![0, 5]]));

    let mut mins: BinaryHeap<Reverse<u64>> = vec![40, 10, 30, 20].into_iter().map(Reverse).collect();
    let mut total = 0;
    while mins.len() > 1 {
        let Reverse(a) = mins.pop().unwrap();
        let Reverse(b) = mins.pop().unwrap();
        total += a + b;
        mins.push(Reverse(a + b));
    }
    println!("huffman cost {total}");

    let words = ["pear", "fig", "banana", "kiwi", "apple"];
    let mut by_len: BinaryHeap<(usize, Reverse<&str>)> = words.iter().map(|w| (w.len(), Reverse(*w))).collect();
    let mut order = Vec::new();
    while let Some((len, Reverse(w))) = by_len.pop() {
        order.push(format!("{w}:{len}"));
    }
    println!("{}", order.join(" "));
    let sorted = BinaryHeap::from(vec![3, 1, 4, 1, 5, 9, 2, 6]).into_sorted_vec();
    println!("{:?}", sorted);
}
