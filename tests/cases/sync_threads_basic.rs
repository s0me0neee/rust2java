use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex, RwLock};
use std::thread;

fn main() {
    // spawn + join with return values
    let handles: Vec<thread::JoinHandle<u64>> = (1..=4u64)
        .map(|k| thread::spawn(move || (1..=k * 1000).sum::<u64>()))
        .collect();
    let sums: Vec<u64> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    println!("sums {:?}", sums);

    // Arc<Mutex<T>> counter
    let counter = Arc::new(Mutex::new(0));
    let mut hs = Vec::new();
    for _ in 0..8 {
        let c = Arc::clone(&counter);
        hs.push(thread::spawn(move || {
            for _ in 0..1000 {
                *c.lock().unwrap() += 1;
            }
        }));
    }
    for h in hs {
        h.join().unwrap();
    }
    println!("counter {}", *counter.lock().unwrap());

    // shared map behind a mutex
    let words = Arc::new(Mutex::new(HashMap::new()));
    let texts = vec!["a b a", "b c", "a c c"];
    let workers: Vec<_> = texts
        .into_iter()
        .map(|t| {
            let words = Arc::clone(&words);
            thread::spawn(move || {
                for w in t.split_whitespace() {
                    let mut m = words.lock().unwrap();
                    *m.entry(w.to_string()).or_insert(0) += 1;
                }
            })
        })
        .collect();
    for w in workers {
        w.join().unwrap();
    }
    let m = words.lock().unwrap();
    let mut keys: Vec<_> = m.iter().collect();
    keys.sort();
    println!("words {:?}", keys);
    drop(m);

    // channel: producers then a consumer
    let (tx, rx) = mpsc::channel();
    for id in 0..3 {
        let tx = tx.clone();
        thread::spawn(move || {
            for j in 0..3 {
                tx.send(id * 10 + j).unwrap();
            }
        });
    }
    drop(tx);
    let mut got: Vec<i32> = rx.iter().collect();
    got.sort();
    println!("got {:?}", got);

    // atomics
    let hits = Arc::new(AtomicUsize::new(0));
    let hs: Vec<_> = (0..4)
        .map(|_| {
            let hits = Arc::clone(&hits);
            thread::spawn(move || {
                for _ in 0..250 {
                    hits.fetch_add(1, Ordering::SeqCst);
                }
            })
        })
        .collect();
    hs.into_iter().for_each(|h| h.join().unwrap());
    println!("hits {}", hits.load(Ordering::SeqCst));

    // RwLock
    let cfg = RwLock::new(String::from("v1"));
    {
        let r = cfg.read().unwrap();
        println!("read {}", *r);
    }
    cfg.write().unwrap().push_str("-patched");
    println!("cfg {}", cfg.read().unwrap());

    // scoped threads borrowing local data
    let data = vec![1, 2, 3, 4, 5, 6];
    let (left, right) = data.split_at(3);
    let (a, b) = thread::scope(|s| {
        let x = s.spawn(|| left.iter().sum::<i32>());
        let y = s.spawn(|| right.iter().sum::<i32>());
        (x.join().unwrap(), y.join().unwrap())
    });
    println!("scoped {a} {b}");

    // a panicking thread
    let r = thread::spawn(|| {
        if true {
            panic!("boom");
        }
        5
    })
    .join();
    println!("panicked {}", r.is_err());
}
