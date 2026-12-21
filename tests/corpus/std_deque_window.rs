use std::collections::VecDeque;

fn sliding_max(xs: &[i32], k: usize) -> Vec<i32> {
    let mut dq: VecDeque<usize> = VecDeque::new();
    let mut out = Vec::new();
    for i in 0..xs.len() {
        while let Some(&back) = dq.back() {
            if xs[back] <= xs[i] {
                dq.pop_back();
            } else {
                break;
            }
        }
        dq.push_back(i);
        if dq[0] + k <= i {
            dq.pop_front();
        }
        if i + 1 >= k {
            out.push(xs[dq[0]]);
        }
    }
    out
}

struct RateLimiter {
    window: u64,
    limit: usize,
    hits: VecDeque<u64>,
}

impl RateLimiter {
    fn allow(&mut self, now: u64) -> bool {
        while self.hits.front().map_or(false, |&t| t + self.window <= now) {
            self.hits.pop_front();
        }
        if self.hits.len() < self.limit {
            self.hits.push_back(now);
            true
        } else {
            false
        }
    }
}

fn josephus(n: usize, k: usize) -> Vec<usize> {
    let mut ring: VecDeque<usize> = (1..=n).collect();
    let mut order = Vec::with_capacity(n);
    while !ring.is_empty() {
        ring.rotate_left((k - 1) % ring.len());
        order.push(ring.pop_front().unwrap());
    }
    order
}

fn main() {
    println!("{:?}", sliding_max(&[1, 3, -1, -3, 5, 3, 6, 7], 3));
    let mut rl = RateLimiter { window: 10, limit: 3, hits: VecDeque::new() };
    let verdicts: Vec<String> = [1, 2, 3, 4, 11, 12, 13, 25]
        .iter()
        .map(|&t| format!("{t}:{}", if rl.allow(t) { "ok" } else { "no" }))
        .collect();
    println!("{}", verdicts.join(" "));
    println!("{:?}", josephus(7, 3));

    let mut d: VecDeque<char> = "racecar".chars().collect();
    let mut pal = true;
    while d.len() > 1 {
        if d.pop_front() != d.pop_back() {
            pal = false;
        }
    }
    println!("palindrome: {pal}");

    let mut hist: VecDeque<String> = VecDeque::with_capacity(3);
    for cmd in ["ls", "cd src", "cargo build", "cargo test", "git status"] {
        if hist.len() == 3 {
            hist.pop_front();
        }
        hist.push_back(cmd.to_string());
    }
    for (i, c) in hist.iter().enumerate() {
        println!("{i}: {c}");
    }
    hist.push_front("first".into());
    println!("{}", hist.len());
    let v: Vec<&String> = hist.iter().rev().collect();
    println!("{:?}", v);
    println!("contains cargo test: {}", hist.contains(&"cargo test".to_string()));
    hist.retain(|s| s.starts_with("c") || s.len() < 6);
    println!("{:?}", hist);
    println!("{:?} {:?}", hist.back(), hist.iter().map(|s| s.len()).max());
}
