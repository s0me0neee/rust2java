use std::cell::{Cell, RefCell};
use std::sync::{Mutex, RwLock};
#[derive(Debug, Clone, PartialEq)]
enum St {
    Idle,
    Run(u32),
}
fn a1(c: &RefCell<(i32, i32)>) {
    *c.borrow_mut() = (1, 2);
}
fn a2(c: &RefCell<(i32, i32)>) {
    c.borrow_mut().0 += 5;
}
fn a3(c: &RefCell<Option<i32>>) {
    *c.borrow_mut() = Some(3);
}
fn a4(c: &RefCell<Option<i32>>) -> Option<i32> {
    c.borrow_mut().take()
}
fn a5(c: &Mutex<St>) {
    let mut g = c.lock().unwrap();
    if let St::Idle = *g {
        *g = St::Run(1);
    } else {
        *g = St::Idle;
    }
}
fn a6(c: &Cell<(i32, i32)>) {
    let (x, y) = c.get();
    c.set((y, x + 1));
}
fn a7(c: &Cell<Option<i32>>) {
    let v = c.take();
    c.set(v.map(|x| x * 2));
}
fn a8(c: &RwLock<Option<String>>) {
    let mut g = c.write().unwrap();
    if g.is_none() {
        *g = Some("s".into());
    } else if let Some(s) = g.as_mut() {
        s.push('!');
    }
}
fn a9(c: &RefCell<(i32, String)>) {
    let mut g = c.borrow_mut();
    g.1.push('q');
    g.0 += 1;
}
fn main() {
    let c = RefCell::new((0, 0));
    a1(&c);
    a2(&c);
    println!("{:?} {}", c.borrow(), c.borrow().1);
    let o = RefCell::new(None);
    a3(&o);
    println!("{:?}", o.borrow());
    println!("{:?} {:?}", a4(&o), o.borrow());
    let s = Mutex::new(St::Idle);
    a5(&s);
    println!("{:?}", s.lock().unwrap());
    a5(&s);
    println!("{:?}", *s.lock().unwrap());
    let t = Cell::new((1, 2));
    a6(&t);
    println!("{:?}", t.get());
    let u = Cell::new(Some(4));
    a7(&u);
    println!("{:?}", u.get());
    let w = RwLock::new(None);
    a8(&w);
    a8(&w);
    println!("{:?}", w.read().unwrap());
    let z = RefCell::new((1, String::from("p")));
    a9(&z);
    println!("{:?}", z.borrow());
    let (n, name) = z.into_inner();
    println!("{n} {name}");
}
