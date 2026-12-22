use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;

static TICKS: AtomicU64 = AtomicU64::new(0);

fn produce(tx: Sender<String>, n: usize) {
    for i in 0..n {
        tx.send(format!("item{i}")).unwrap();
    }
}

fn drain(rx: Receiver<String>) -> Vec<String> {
    let mut out = Vec::new();
    while let Ok(s) = rx.recv() {
        out.push(s);
    }
    out
}

struct Bank {
    accounts: Arc<Mutex<Vec<i64>>>,
}

impl Bank {
    fn transfer(&self, from: usize, to: usize, amt: i64) -> bool {
        let mut acc = self.accounts.lock().unwrap();
        if acc[from] < amt {
            return false;
        }
        acc[from] -= amt;
        acc[to] += amt;
        true
    }
}

fn main() {
    let (tx, rx) = mpsc::channel();
    produce(tx, 3);
    println!("{:?}", drain(rx));

    let (tx, rx) = mpsc::channel::<i32>();
    for i in 0..4 {
        let tx = tx.clone();
        tx.send(i * i).unwrap();
    }
    drop(tx);
    println!("sum {}", rx.iter().sum::<i32>());

    let c = Rc::new(RefCell::new(5));
    {
        let mut g = c.borrow_mut();
        *g += 1;
    }
    println!("refcell {}", c.borrow());

    let m = Arc::new(Mutex::new(10));
    let hs: Vec<_> = (0..3)
        .map(|_| {
            let m = Arc::clone(&m);
            thread::spawn(move || {
                let mut g = m.lock().unwrap();
                *g *= 2;
                TICKS.fetch_add(1, Ordering::Relaxed);
            })
        })
        .collect();
    for h in hs {
        h.join().unwrap();
    }
    println!("mutex {} ticks {}", *m.lock().unwrap(), TICKS.load(Ordering::Relaxed));

    let (tx, rx) = mpsc::sync_channel(1);
    let producer = thread::spawn(move || {
        for i in 1..=5 {
            tx.send(i).unwrap();
        }
        "done".to_string()
    });
    let got: Vec<u32> = rx.iter().collect();
    println!("{:?} {}", got, producer.join().unwrap());

    let bank = Arc::new(Bank { accounts: Arc::new(Mutex::new(vec![100, 100, 100])) });
    let workers: Vec<_> = (0..3)
        .map(|k| {
            let bank = Arc::clone(&bank);
            thread::spawn(move || {
                let mut ok = 0;
                for _ in 0..10 {
                    if bank.transfer(k, (k + 1) % 3, 7) {
                        ok += 1;
                    }
                }
                ok
            })
        })
        .collect();
    let oks: Vec<i32> = workers.into_iter().map(|w| w.join().unwrap()).collect();
    let total: i64 = bank.accounts.lock().unwrap().iter().sum();
    println!("oks {} total {}", oks.iter().sum::<i32>(), total);

    let stop = Arc::new(AtomicBool::new(false));
    let s2 = Arc::clone(&stop);
    let spinner = thread::spawn(move || {
        let mut spins = 0u64;
        while !s2.load(Ordering::Acquire) {
            spins += 1;
        }
        spins > 0
    });
    thread::sleep(std::time::Duration::from_millis(20));
    stop.store(true, Ordering::Release);
    println!("spun {}", spinner.join().unwrap());
}
