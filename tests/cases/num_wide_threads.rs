use std::sync::{
    Arc, Mutex, RwLock,
    atomic::{AtomicUsize, Ordering},
    mpsc,
};
use std::thread;
fn work(id: usize, n: usize) -> usize {
    (1..=n).map(|x| x * (id + 1) * 100_000).sum()
}
fn main() {
    let hits = Arc::new(AtomicUsize::new(0));
    let total = Arc::new(Mutex::new(vec![0usize; 3]));
    let best = Arc::new(RwLock::new(vec![0usize, 0]));
    let mut hs = Vec::new();
    for id in 0..3 {
        let (hits, total, best) = (Arc::clone(&hits), Arc::clone(&total), Arc::clone(&best));
        hs.push(thread::spawn(move || {
            let w = work(id, 1_000);
            hits.fetch_add(id + 1, Ordering::SeqCst);
            total.lock().unwrap()[id] += w;
            let mut b = best.write().unwrap();
            if w > b[0] {
                b[0] = w;
                b[1] = id;
            }
            w
        }));
    }
    let rs: Vec<usize> = hs.into_iter().map(|h| h.join().unwrap()).collect();
    println!(
        "{:?} {} {:?} {:?}",
        rs,
        hits.load(Ordering::SeqCst),
        total.lock().unwrap(),
        best.read().unwrap()
    );
    let (tx, rx) = mpsc::channel();
    for i in 0..3usize {
        let tx = tx.clone();
        thread::spawn(move || {
            tx.send((i, i * 3_000_000_000)).unwrap();
        });
    }
    drop(tx);
    let mut got: Vec<(usize, usize)> = rx.iter().collect();
    got.sort();
    println!("{got:?}");
}
