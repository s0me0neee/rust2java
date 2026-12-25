use std::collections::VecDeque;
use std::sync::{Arc, Barrier, Condvar, Mutex};
use std::thread;
use std::time::Duration;
struct Queue<T> {
    items: Mutex<VecDeque<T>>,
    ready: Condvar,
}
impl<T> Queue<T> {
    fn new() -> Self {
        Queue {
            items: Mutex::new(VecDeque::new()),
            ready: Condvar::new(),
        }
    }
    fn push(&self, t: T) {
        self.items.lock().unwrap().push_back(t);
        self.ready.notify_one();
    }
    fn pop(&self) -> T {
        let mut q = self.items.lock().unwrap();
        loop {
            if let Some(t) = q.pop_front() {
                return t;
            }
            q = self.ready.wait(q).unwrap();
        }
    }
}
fn main() {
    let pair = Arc::new((Mutex::new(false), Condvar::new()));
    let pair2 = Arc::clone(&pair);
    let h = thread::spawn(move || {
        let (lock, cvar) = &*pair2;
        let mut started = lock.lock().unwrap();
        *started = true;
        cvar.notify_one();
    });
    let (lock, cvar) = &*pair;
    let mut started = lock.lock().unwrap();
    while !*started {
        started = cvar.wait(started).unwrap();
    }
    println!("started {}", *started);
    drop(started);
    h.join().unwrap();
    let q = Arc::new(Queue::new());
    let q2 = Arc::clone(&q);
    let c = thread::spawn(move || {
        let mut s = 0;
        for _ in 0..5 {
            s += q2.pop();
        }
        s
    });
    for i in 1..=5 {
        q.push(i);
    }
    println!("sum {}", c.join().unwrap());
    let state = Arc::new((Mutex::new(3), Condvar::new()));
    let st = state.clone();
    let w = thread::spawn(move || {
        for _ in 0..3 {
            let mut g = st.0.lock().unwrap();
            *g -= 1;
            st.1.notify_all();
        }
    });
    let g = state
        .1
        .wait_while(state.0.lock().unwrap(), |n| *n > 0)
        .unwrap();
    println!("pending {}", *g);
    drop(g);
    w.join().unwrap();
    let never = (Mutex::new(false), Condvar::new());
    let g = never.0.lock().unwrap();
    let (g, res) = never.1.wait_timeout(g, Duration::from_millis(5)).unwrap();
    println!("{} {}", *g, res.timed_out());
    let barrier = Arc::new(Barrier::new(3));
    let hits = Arc::new(Mutex::new(0));
    let hs: Vec<_> = (0..3)
        .map(|_| {
            let (b, hits) = (barrier.clone(), hits.clone());
            thread::spawn(move || {
                *hits.lock().unwrap() += 1;
                let r = b.wait();
                assert_eq!(*hits.lock().unwrap(), 3);
                r.is_leader()
            })
        })
        .collect();
    let leaders = hs
        .into_iter()
        .map(|h| h.join().unwrap())
        .filter(|l| *l)
        .count();
    println!("leaders {leaders}");
    let b1 = Barrier::new(1);
    b1.wait();
    println!("done");
}
