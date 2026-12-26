use std::cmp::Ordering;
use std::collections::{BinaryHeap, VecDeque};
use std::rc::Rc;

#[derive(Debug, Clone)]
struct Process {
    name: Rc<str>,
    arrival: u32,
    burst: u32,
    priority: u8,
}

#[derive(Debug, Clone, Copy, Default)]
struct Stats {
    waiting: f64,
    turnaround: f64,
    switches: u32,
}

#[derive(Debug, PartialEq, Eq)]
struct Ready {
    priority: u8,
    arrival: u32,
    index: usize,
}

impl Ord for Ready {
    fn cmp(&self, other: &Self) -> Ordering {
        self.priority
            .cmp(&other.priority)
            .then_with(|| other.arrival.cmp(&self.arrival))
            .then_with(|| other.index.cmp(&self.index))
    }
}

impl PartialOrd for Ready {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

trait Scheduler {
    fn name(&self) -> String;
    fn admit(&mut self, index: usize, p: &Process);
    fn next(&mut self) -> Option<usize>;
    fn quantum(&self) -> Option<u32> {
        None
    }
}

struct RoundRobin {
    queue: VecDeque<usize>,
    slice: u32,
}

struct Priority {
    heap: BinaryHeap<Ready>,
}

struct ShortestFirst {
    ready: Vec<(u32, usize)>,
}

impl Scheduler for RoundRobin {
    fn name(&self) -> String {
        format!("round robin ({})", self.slice)
    }
    fn admit(&mut self, index: usize, _: &Process) {
        self.queue.push_back(index);
    }
    fn next(&mut self) -> Option<usize> {
        self.queue.pop_front()
    }
    fn quantum(&self) -> Option<u32> {
        Some(self.slice)
    }
}

impl Scheduler for Priority {
    fn name(&self) -> String {
        "priority".to_string()
    }
    fn admit(&mut self, index: usize, p: &Process) {
        self.heap.push(Ready { priority: p.priority, arrival: p.arrival, index });
    }
    fn next(&mut self) -> Option<usize> {
        self.heap.pop().map(|r| r.index)
    }
}

impl Scheduler for ShortestFirst {
    fn name(&self) -> String {
        String::from("shortest first")
    }
    fn admit(&mut self, index: usize, p: &Process) {
        let at = self.ready.partition_point(|&(b, _)| b <= p.burst);
        self.ready.insert(at, (p.burst, index));
    }
    fn next(&mut self) -> Option<usize> {
        if self.ready.is_empty() { None } else { Some(self.ready.remove(0).1) }
    }
}

fn simulate(procs: &[Process], sched: &mut dyn Scheduler) -> (String, Stats) {
    let mut left: Vec<u32> = procs.iter().map(|p| p.burst).collect();
    let mut arrivals: Vec<usize> = (0..procs.len()).collect();
    arrivals.sort_by_key(|&i| procs[i].arrival);
    let mut arrivals = arrivals.into_iter().peekable();
    let mut clock = 0;
    let mut chart = String::new();
    let mut stats = Stats::default();
    let mut done = 0;
    while done < procs.len() {
        while let Some(i) = arrivals.next_if(|&i| procs[i].arrival <= clock) {
            sched.admit(i, &procs[i]);
        }
        let Some(current) = sched.next() else {
            chart.push('_');
            clock += 1;
            continue;
        };
        let run = sched.quantum().map_or(left[current], |q| q.min(left[current]));
        chart.extend(std::iter::repeat(procs[current].name.chars().next().unwrap()).take(run as usize));
        clock += run;
        left[current] -= run;
        stats.switches += 1;
        while let Some(i) = arrivals.next_if(|&i| procs[i].arrival <= clock) {
            sched.admit(i, &procs[i]);
        }
        if left[current] == 0 {
            done += 1;
            let turnaround = clock - procs[current].arrival;
            stats.turnaround += turnaround as f64;
            stats.waiting += f64::from(turnaround - procs[current].burst);
        } else {
            sched.admit(current, &procs[current]);
        }
    }
    let n = procs.len() as f64;
    stats.waiting /= n;
    stats.turnaround /= n;
    (chart, stats)
}

fn main() {
    let procs: Vec<Process> = [("ant", 0, 5, 2), ("bee", 1, 3, 9), ("cat", 2, 1, 5), ("dog", 12, 4, 1), ("elk", 13, 2, 7)]
        .iter()
        .map(|&(name, arrival, burst, priority)| Process { name: Rc::from(name), arrival, burst, priority })
        .collect();
    let mut all: Vec<Box<dyn Scheduler>> = vec![
        Box::new(RoundRobin { queue: VecDeque::new(), slice: 2 }),
        Box::new(Priority { heap: BinaryHeap::new() }),
        Box::new(ShortestFirst { ready: vec![] }),
    ];
    let mut best: Option<(String, f64)> = None;
    for s in all.iter_mut() {
        let (chart, stats) = simulate(&procs, s.as_mut());
        println!("{:<16} {chart} wait {:.2} turnaround {:.2} switches {}", s.name(), stats.waiting, stats.turnaround, stats.switches);
        if best.as_ref().is_none_or(|(_, w)| stats.waiting < *w) {
            best = Some((s.name(), stats.waiting));
        }
    }
    if let Some((name, wait)) = best {
        println!("best: {name} at {wait}");
    }
}
