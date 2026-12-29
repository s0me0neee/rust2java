use std::cell::{Cell, RefCell};
use std::rc::Rc;
struct Counter {
    log: Vec<u32>,
    shared: Rc<RefCell<u32>>,
}
impl Counter {
    fn new(shared: Rc<RefCell<u32>>) -> Self {
        Counter {
            log: vec![],
            shared,
        }
    }
    fn hit(&mut self, n: u32) {
        self.log.push(n);
        *self.shared.borrow_mut() += n;
    }
    fn seen(&self) -> u32 {
        *self.shared.borrow()
    }
}
struct Id {
    next: Rc<Cell<i32>>,
    own: Cell<i32>,
    name: Rc<RefCell<String>>,
}
impl Id {
    fn take(&self) -> i32 {
        let n = self.next.get();
        self.next.set(n + 1);
        self.own.set(self.own.get() + 10);
        self.name.borrow_mut().push('x');
        n
    }
}
struct Pair(Rc<RefCell<bool>>, i32);
fn main() {
    let total = Rc::new(RefCell::new(0));
    let mut a = Counter::new(Rc::clone(&total));
    let mut b = Counter {
        log: vec![],
        shared: total.clone(),
    };
    a.hit(3);
    b.hit(4);
    a.hit(5);
    println!(
        "{:?} {:?} {} {} {}",
        a.log,
        b.log,
        a.seen(),
        b.shared.borrow(),
        total.borrow()
    );
    let next = Rc::new(Cell::new(1));
    let i = Id {
        next: next.clone(),
        own: Cell::new(0),
        name: Rc::new(RefCell::new("n".to_string())),
    };
    let j = Id {
        next: Rc::clone(&next),
        own: Cell::new(0),
        name: i.name.clone(),
    };
    println!(
        "{} {} {} {} {} {}",
        i.take(),
        j.take(),
        i.take(),
        next.get(),
        i.own.get(),
        j.name.borrow()
    );
    let p = Pair(Rc::new(RefCell::new(false)), 2);
    let q = p.0.clone();
    *q.borrow_mut() = true;
    println!("{} {}", p.0.borrow(), p.1);
}
