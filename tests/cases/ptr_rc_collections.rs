// Rc<RefCell<T>> / Rc<Cell<T>> of numbers and Strings inside collections: List<int[]> of shared cells.
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

fn bump_all(cells: &[Rc<RefCell<i32>>], by: i32) {
    for c in cells {
        *c.borrow_mut() += by;
    }
}

fn main() {
    let counter = Rc::new(RefCell::new(0));
    let handles: Vec<Rc<RefCell<i32>>> = (0..3).map(|_| Rc::clone(&counter)).collect();
    for (i, h) in handles.iter().enumerate() {
        *h.borrow_mut() += i as i32 + 1;
    }
    bump_all(&handles, 10);
    println!("counter = {} via handle {}", counter.borrow(), handles[2].borrow());

    let names: Vec<Rc<RefCell<String>>> = vec![Rc::new(RefCell::new("a".to_string()))];
    let alias = Rc::clone(&names[0]);
    alias.borrow_mut().push_str("bc");
    println!("{}", names[0].borrow());

    let mut by_key: HashMap<&str, Rc<Cell<u32>>> = HashMap::new();
    let shared = Rc::new(Cell::new(1u32));
    by_key.insert("x", shared.clone());
    by_key.insert("y", shared.clone());
    by_key["x"].set(by_key["y"].get() * 7);
    let first: Option<Rc<RefCell<i32>>> = handles.first().cloned();
    if let Some(f) = first {
        *f.borrow_mut() *= 2;
    }
    println!("{} {}", shared.get(), counter.borrow());
}
