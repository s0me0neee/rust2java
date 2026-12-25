use crate::stats::HITS;
use std::sync::atomic::Ordering;
use std::sync::mpsc;
use std::thread;
pub fn run(workers: usize, jobs: u32) -> Vec<u32> {
    let (tx, rx) = mpsc::channel();
    let mut hs = Vec::new();
    for w in 0..workers {
        let tx = tx.clone();
        hs.push(thread::spawn(move || {
            for j in 0..jobs {
                if j as usize % 3 == w {
                    HITS.fetch_add(1, Ordering::SeqCst);
                    tx.send(j * j).unwrap();
                }
            }
        }));
    }
    drop(tx);
    let mut out: Vec<u32> = rx.iter().collect();
    for h in hs {
        h.join().unwrap();
    }
    out.sort();
    out.truncate(5);
    out
}
