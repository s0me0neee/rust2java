use std::cell::{Cell, RefCell};
use std::sync::Mutex;
#[derive(Debug, Clone, PartialEq)]
enum St {
    Idle,
    Run(u32),
}
struct S {
    n: Mutex<i32>,
    t: RefCell<(i32, i32)>,
    o: RefCell<Option<String>>,
    e: Mutex<St>,
    v: RefCell<Vec<i32>>,
    c: Cell<Option<i32>>,
    s: RefCell<String>,
}
impl S {
    fn f1(&self) {
        let mut g = self.n.lock().unwrap();
        *g += 1;
        *g *= 3;
    }
    fn f2(&self) {
        let mut g = self.t.borrow_mut();
        *g = (g.1 + 1, g.0);
        g.1 += 7;
    }
    fn f3(&self) -> usize {
        let mut g = self.o.borrow_mut();
        if g.is_none() {
            *g = Some(String::from("k"));
        }
        g.as_ref().unwrap().len()
    }
    fn f4(&self) {
        let mut g = self.e.lock().unwrap();
        *g = match &*g {
            St::Idle => St::Run(1),
            St::Run(n) => St::Run(n + 1),
        };
    }
    fn f5(&self) {
        let mut g = self.v.borrow_mut();
        *g = vec![5, 6];
        g.push(7);
    }
    fn f6(&self) {
        *self.v.borrow_mut() = vec![1];
        self.c.set(Some(2));
        *self.o.borrow_mut() = None;
    }
    fn f7(&self) {
        let mut g = self.s.borrow_mut();
        g.push_str("ab");
        *g = g.to_uppercase();
    }
    fn f8(&self) -> i32 {
        let g = self.n.lock().unwrap();
        *g + 1
    }
}
fn main() {
    let s = S {
        n: Mutex::new(1),
        t: RefCell::new((1, 2)),
        o: RefCell::new(None),
        e: Mutex::new(St::Idle),
        v: RefCell::new(vec![]),
        c: Cell::new(None),
        s: RefCell::new(String::new()),
    };
    s.f1();
    println!("{}", s.n.lock().unwrap());
    s.f2();
    println!("{:?}", s.t.borrow());
    println!("{} {:?}", s.f3(), s.o.borrow());
    s.f4();
    s.f4();
    println!("{:?}", s.e.lock().unwrap());
    s.f5();
    println!("{:?}", s.v.borrow());
    s.f6();
    println!("{:?} {:?} {:?}", s.v.borrow(), s.c.get(), s.o.borrow());
    s.f7();
    println!("{} {}", s.s.borrow(), s.f8());
    {
        let mut g = s.n.lock().unwrap();
        *g = 40;
    }
    {
        let mut g = s.t.borrow_mut();
        g.0 = 9;
    }
    println!("{} {:?}", s.f8(), s.t.borrow());
}
