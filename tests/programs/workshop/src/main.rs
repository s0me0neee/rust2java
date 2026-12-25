mod job;
mod shelf;

use job::{Job, rename};
use shelf::{Shelf, Stats, set};

fn main() {
    let mut stats = Stats { done: 0, label: String::from("shift") };
    let mut jobs = vec![Job::Queued { priority: 2 }, Job::Queued { priority: 0 }];
    for round in 0..4 {
        for job in jobs.iter_mut() {
            job.advance("ann");
        }
        rename(&mut jobs[0], "bob");
        println!("{round}: {jobs:?}");
    }
    for job in &jobs {
        stats.count(job);
    }
    stats.label_mut().push_str(" one");
    println!("{} {}", stats.label, stats.done);

    let mut numbers = Shelf::new(vec![1, 2, 3]);
    if let Some(n) = numbers.top() {
        *n *= 10;
    }
    numbers.replace(0, 7);
    println!("{:?}", numbers.items);
    let mut shelf = Shelf::new(jobs);
    if let Some(job) = shelf.top() {
        *job = Job::Queued { priority: 5 };
        job.advance("cy");
    }
    println!("{:?}", shelf.items);

    let old = set(&mut stats.done, 40);
    let was = set(&mut stats.label, "night".to_string());
    println!("{old} {was} {} {}", stats.done, stats.label);
}
