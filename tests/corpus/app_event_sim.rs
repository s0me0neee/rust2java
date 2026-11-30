use std::cmp::Reverse;
use std::collections::{BinaryHeap, VecDeque};

struct Sim {
    now: u64,
    events: BinaryHeap<Reverse<(u64, usize, String)>>,
    seq: usize,
    handlers: Vec<(String, Box<dyn FnMut(u64, &str) -> Option<(u64, String)>>)>,
    trace: Vec<String>,
}

impl Sim {
    fn new() -> Self {
        Sim { now: 0, events: BinaryHeap::new(), seq: 0, handlers: Vec::new(), trace: Vec::new() }
    }

    fn schedule(&mut self, at: u64, what: &str) {
        self.seq += 1;
        self.events.push(Reverse((at, self.seq, what.to_string())));
    }

    fn on(&mut self, prefix: &str, f: Box<dyn FnMut(u64, &str) -> Option<(u64, String)>>) {
        self.handlers.push((prefix.to_string(), f));
    }

    fn run(&mut self, until: u64) {
        while let Some(Reverse((at, _, what))) = self.events.pop() {
            if at > until {
                self.trace.push(format!("stop before {}@{}", what, at));
                break;
            }
            self.now = at;
            let mut follow = Vec::new();
            for (prefix, h) in self.handlers.iter_mut() {
                if what.starts_with(prefix.as_str()) {
                    if let Some(next) = h(at, &what) {
                        follow.push(next);
                    }
                }
            }
            self.trace.push(format!("t={} {}", at, what));
            for (delay, name) in follow {
                self.schedule(at + delay, &name);
            }
        }
    }
}

fn main() {
    let mut sim = Sim::new();
    let mut arrivals = 0;
    sim.on("arrive", Box::new(move |_t, _w| {
        arrivals += 1;
        if arrivals < 3 { Some((4, "arrive".to_string())) } else { None }
    }));
    sim.on("arrive", Box::new(|t, _| Some((2 + t % 3, format!("serve#{}", t)))));
    sim.schedule(1, "arrive");
    sim.schedule(6, "tick");
    sim.run(12);
    for line in &sim.trace {
        println!("{}", line);
    }
    println!("now={} pending={}", sim.now, sim.events.len());

    let mut queue: VecDeque<(&str, u32)> = VecDeque::from(vec![("a", 3), ("b", 1), ("c", 2)]);
    let mut order = Vec::new();
    while let Some((name, left)) = queue.pop_front() {
        order.push(name);
        if left > 1 {
            queue.push_back((name, left - 1));
        }
    }
    println!("{}", order.concat());
}
