use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::{Arc, Mutex, RwLock};
fn bump(c: &Rc<RefCell<i32>>) {
    let mut g = c.borrow_mut();
    *g += 1;
}
fn first(v: &[Rc<RefCell<i32>>]) -> Rc<RefCell<i32>> {
    v[0].clone()
}
struct Bank {
    accts: Vec<Mutex<i64>>,
    names: RwLock<Vec<String>>,
    grid: [[Cell<i32>; 2]; 2],
}
impl Bank {
    fn move_(&self, a: usize, b: usize, n: i64) -> bool {
        let mut x = self.accts[a].lock().unwrap();
        let mut y = self.accts[b].lock().unwrap();
        if *x < n {
            return false;
        }
        *x -= n;
        *y += n;
        true
    }
    fn total(&self) -> i64 {
        self.accts.iter().map(|a| *a.lock().unwrap()).sum()
    }
}
fn main() {
    let v: Vec<Rc<RefCell<i32>>> = (0..3).map(|i| Rc::new(RefCell::new(i))).collect();
    for c in &v {
        bump(c);
        let mut g = c.borrow_mut();
        *g *= 10;
    }
    for c in v.iter().skip(1) {
        let mut g = c.borrow_mut();
        *g += 1;
    }
    v.iter().for_each(|c| {
        let mut g = c.borrow_mut();
        *g += 100;
    });
    println!("{:?}", v.iter().map(|c| *c.borrow()).collect::<Vec<_>>());
    let f = first(&v);
    {
        let mut g = f.borrow_mut();
        *g = -1;
    }
    println!("{} {}", v[0].borrow(), f.borrow());
    let opt = Some(v[1].clone());
    if let Some(c) = &opt {
        let mut g = c.borrow_mut();
        *g = 7;
    }
    println!("{}", v[1].borrow());
    let b = Bank {
        accts: vec![Mutex::new(10), Mutex::new(5)],
        names: RwLock::new(vec![]),
        grid: Default::default(),
    };
    println!("{} {} {}", b.move_(0, 1, 4), b.move_(0, 1, 40), b.total());
    println!(
        "{} {}",
        b.accts[0].lock().unwrap(),
        b.accts[1].lock().unwrap()
    );
    {
        let mut n = b.names.write().unwrap();
        n.push("x".into());
        *n = n.iter().map(|s| s.repeat(2)).collect();
    }
    println!("{:?}", b.names.read().unwrap());
    b.grid[1][0].set(4);
    println!("{}", b.grid[1][0].get() + b.grid[0][0].get());
    let m = Arc::new(Mutex::new(1));
    if let Ok(mut g) = m.lock() {
        *g += 5;
    }
    match m.try_lock() {
        Ok(mut g) => *g *= 2,
        Err(_) => println!("busy"),
    }
    println!("{}", m.lock().unwrap());
    let t = Mutex::new((1, 2));
    if let Ok(mut g) = t.lock() {
        g.0 = 8;
    }
    println!("{:?}", t.lock().unwrap());
    let z = t.into_inner().unwrap();
    println!("{}", z.0 + z.1);
    let r = RefCell::new(3);
    {
        let g = &mut *r.borrow_mut();
        *g += 1;
    }
    {
        let mut g = r.borrow_mut();
        let h = &mut *g;
        *h += 1;
    }
    println!("{}", r.borrow());
    let w = Cell::new(1);
    let ws = [&w, &w];
    ws[0].set(5);
    println!("{}", ws[1].get());
    let c = RefCell::new((1, String::from("a")));
    {
        let (n, s) = &mut *c.borrow_mut();
        *n += 1;
        s.push('b');
    }
    println!("{:?}", c.borrow());
    {
        let mut g = c.borrow_mut();
        let (n, s) = &mut *g;
        *n += 1;
        s.push('c');
    }
    println!("{:?}", c.borrow());
    let o = RefCell::new(Some(1));
    if let Some(x) = &mut *o.borrow_mut() {
        *x += 1;
    }
    if let Some(x) = o.borrow_mut().as_mut() {
        *x *= 5;
    }
    while let Some(x) = o.borrow_mut().take() {
        println!("{x}");
    }
    println!("{:?}", o.borrow());
}
