use std::cell::Cell;
use std::rc::Rc;
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicUsize, Ordering},
};
fn main() {
    let flag = Arc::new(AtomicBool::new(false));
    let hits = Arc::new(AtomicUsize::new(0));
    let (f, n) = (flag.clone(), hits.clone());
    f.store(true, Ordering::SeqCst);
    n.fetch_add(2, Ordering::SeqCst);
    println!(
        "{} {}",
        flag.load(Ordering::SeqCst),
        hits.load(Ordering::SeqCst)
    );
    let c = Rc::new(Cell::new(1));
    let (d, e) = (Rc::clone(&c), 5);
    d.set(e);
    println!("{}", c.get());
}
