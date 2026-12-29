use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
#[derive(Debug, Clone, Default)]
struct P {
    x: i32,
    tags: Vec<String>,
}
fn reset(c: &RefCell<Vec<i32>>) {
    *c.borrow_mut() = vec![0];
}
fn fill(m: &Mutex<HashMap<String, i32>>) {
    let mut g = m.lock().unwrap();
    *g = HashMap::from([("a".to_string(), 1)]);
    g.insert("b".into(), 2);
}
fn setp(p: &RefCell<P>) {
    *p.borrow_mut() = P {
        x: 5,
        tags: vec!["t".into()],
    };
}
fn swap(a: &RefCell<P>) -> P {
    std::mem::take(&mut *a.borrow_mut())
}
fn main() {
    let c = RefCell::new(vec![1, 2]);
    reset(&c);
    println!("{:?}", c.borrow());
    {
        let mut g = c.borrow_mut();
        *g = vec![7, 8];
        g.pop();
    }
    println!("{:?}", c.borrow());
    let m = Mutex::new(HashMap::new());
    fill(&m);
    {
        let g = m.lock().unwrap();
        println!("{} {}", g.len(), g["b"]);
    }
    let p = RefCell::new(P::default());
    setp(&p);
    println!("{:?}", p.borrow());
    {
        let mut g = p.borrow_mut();
        *g = P {
            x: g.x + 1,
            tags: vec![],
        };
    }
    println!("{:?}", p.borrow());
    println!("{:?}", swap(&p));
    println!("{:?}", p.borrow());
    let s = Rc::new(RefCell::new(vec![1]));
    let t = s.clone();
    *t.borrow_mut() = vec![4, 5];
    {
        let mut g = s.borrow_mut();
        g.push(6);
        *g = g.iter().rev().cloned().collect();
    }
    println!("{:?} {:?}", s.borrow(), t.borrow());
    let q = Arc::new(Mutex::new(P::default()));
    let r = Arc::clone(&q);
    {
        let mut g = r.lock().unwrap();
        *g = P {
            x: 3,
            tags: vec!["z".into()],
        };
    }
    *r.lock().unwrap() = P { x: 4, tags: vec![] };
    println!("{:?}", q.lock().unwrap());
}
