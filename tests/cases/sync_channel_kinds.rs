use std::sync::{
    Arc, Condvar, Mutex,
    atomic::{AtomicBool, AtomicUsize, Ordering},
    mpsc,
};
use std::thread;
use std::time::Duration;
fn main() {
    let (tx, rx) = mpsc::channel();
    let hs: Vec<_> = (0..3)
        .map(|i| {
            let tx = tx.clone();
            thread::spawn(move || {
                for j in 0..3 {
                    tx.send(i * 10 + j).unwrap();
                }
                i
            })
        })
        .collect();
    drop(tx);
    let mut got: Vec<i32> = rx.iter().collect();
    got.sort();
    println!(
        "{:?} {:?}",
        got,
        hs.into_iter()
            .map(|h| h.join().unwrap())
            .collect::<Vec<_>>()
    );
    let (tx, rx) = mpsc::sync_channel::<String>(1);
    let h = thread::spawn(move || {
        for s in ["a", "b", "c"] {
            tx.send(s.to_string()).unwrap();
        }
    });
    println!("{:?}", rx.recv());
    for s in rx.iter() {
        print!("{s} ");
    }
    h.join().unwrap();
    println!("{:?} {:?}", rx.try_recv(), rx.recv());
    let (tx, rx) = mpsc::channel::<i32>();
    println!(
        "{:?} {:?}",
        rx.try_recv(),
        rx.recv_timeout(Duration::from_millis(5))
    );
    tx.send(4).unwrap();
    println!(
        "{:?} {:?}",
        rx.recv_timeout(Duration::from_millis(5)),
        rx.try_iter().count()
    );
    drop(rx);
    println!("{:?}", tx.send(9).is_err());
    let pair = Arc::new((Mutex::new(false), Condvar::new()));
    let p2 = Arc::clone(&pair);
    let t = thread::spawn(move || {
        thread::sleep(Duration::from_millis(3));
        *p2.0.lock().unwrap() = true;
        p2.1.notify_one();
    });
    let mut ready = pair.0.lock().unwrap();
    while !*ready {
        ready = pair.1.wait(ready).unwrap();
    }
    println!("{}", *ready);
    drop(ready);
    t.join().unwrap();
    let flag = Arc::new(AtomicBool::new(false));
    let hits = Arc::new(AtomicUsize::new(0));
    let (f, n) = (flag.clone(), hits.clone());
    let spin = thread::spawn(move || {
        while !f.load(Ordering::SeqCst) {
            n.fetch_add(0, Ordering::SeqCst);
        }
        7
    });
    flag.store(true, Ordering::SeqCst);
    println!("{} {}", spin.join().unwrap(), hits.load(Ordering::SeqCst));
    let mut parts = vec![1, 2, 3, 4];
    let total: i32 = thread::scope(|s| {
        let hs: Vec<_> = parts
            .chunks_mut(2)
            .map(|c| {
                s.spawn(move || {
                    c[0] += 10;
                    c.iter().sum::<i32>()
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).sum()
    });
    println!("{} {:?}", total, parts);
    println!(
        "{}",
        thread::spawn(|| {
            if true {
                panic!("no");
            }
        })
        .join()
        .is_err()
    );
}
