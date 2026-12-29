use std::cell::RefCell;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock};
struct C {
    n: Mutex<i32>,
    t: Mutex<Option<i32>>,
    m: Arc<Mutex<u64>>,
    v: Mutex<Vec<i32>>,
}
impl C {
    fn a(&self) -> i32 {
        if let Ok(mut g) = self.n.lock() {
            *g += 5;
            return *g;
        }
        0
    }
    fn b(&self) {
        match self.m.lock() {
            Ok(mut g) => {
                *g += 2;
                *g *= 3;
            }
            Err(_) => println!("poisoned"),
        }
    }
    fn c(&self) -> bool {
        if let Ok(mut g) = self.t.try_lock() {
            *g = Some(4);
            true
        } else {
            false
        }
    }
    fn d(&self) {
        let mut g = self.n.lock().unwrap_or_else(|e| e.into_inner());
        *g -= 1;
        let mut h = self.m.lock().unwrap_or_else(PoisonError::into_inner);
        *h += 1;
    }
    fn e(&self) -> usize {
        if let Ok(mut g) = self.v.lock() {
            g.push(1);
            *g = vec![3, 4];
        }
        match self.v.lock() {
            Ok(g) => g.len(),
            Err(_) => 0,
        }
    }
    fn f(&self) -> i32 {
        match self.n.lock() {
            Ok(g) => *g * 10,
            Err(_) => -1,
        }
    }
    fn g(&self) {
        *self.m.lock().unwrap_or_else(|e| e.into_inner()) += 100;
        if let Ok(g) = self.m.lock() {
            println!("{}", *g);
        }
    }
}
fn main() {
    let c = C {
        n: Mutex::new(1),
        t: Mutex::new(None),
        m: Arc::new(Mutex::new(1)),
        v: Mutex::new(vec![]),
    };
    println!("{} {}", c.a(), c.a());
    c.b();
    println!("{}", c.m.lock().unwrap());
    println!("{} {:?}", c.c(), c.t.lock().unwrap());
    c.d();
    println!("{} {}", c.n.lock().unwrap(), c.m.lock().unwrap());
    println!("{} {}", c.e(), c.f());
    c.g();
    let r = RwLock::new(5);
    {
        let a = r.read().unwrap();
        println!("{}", *a + 1);
    }
    if let Ok(mut w) = r.write() {
        *w = 9;
    }
    println!("{}", *r.read().unwrap());
    let s = RefCell::new(1);
    if let Ok(mut g) = s.try_borrow_mut() {
        *g += 1;
    }
    println!("{}", s.borrow());
}
#[allow(dead_code)]
fn keep<'a>(m: &'a Mutex<Vec<i32>>) -> MutexGuard<'a, Vec<i32>> {
    m.lock().unwrap()
}
