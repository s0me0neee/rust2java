use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
#[derive(Debug, Clone, PartialEq)]
enum St {
    Idle,
    Run(u32),
}
struct H {
    t: Rc<RefCell<(i32, i32)>>,
    o: Rc<RefCell<Option<i32>>>,
}
fn main() {
    let a = Rc::new(RefCell::new((1, 2)));
    let b = Rc::clone(&a);
    {
        let mut g = b.borrow_mut();
        *g = (g.1, g.0);
    }
    a.borrow_mut().0 += 10;
    *b.borrow_mut() = (12, 77);
    println!("{:?} {:?}", a.borrow(), b.borrow());
    let o = Rc::new(RefCell::new(None::<i32>));
    let p = o.clone();
    *p.borrow_mut() = Some(4);
    println!("{:?}", o.borrow());
    println!("{:?}", o.borrow_mut().take());
    println!("{:?} {:?}", p.borrow(), p.borrow().is_none());
    let m = Arc::new(Mutex::new(St::Idle));
    let m2 = Arc::clone(&m);
    let h = std::thread::spawn(move || {
        let mut g = m2.lock().unwrap();
        *g = St::Run(3);
    });
    h.join().unwrap();
    println!("{:?}", m.lock().unwrap());
    let t = Arc::new(Mutex::new((0usize, String::new())));
    let hs: Vec<_> = (0..3)
        .map(|i| {
            let t = Arc::clone(&t);
            std::thread::spawn(move || {
                let mut g = t.lock().unwrap();
                g.0 += i;
                g.1.push('x');
            })
        })
        .collect();
    for h in hs {
        h.join().unwrap();
    }
    println!("{:?}", t.lock().unwrap());
    let h = H {
        t: a.clone(),
        o: Rc::new(RefCell::new(Some(1))),
    };
    h.t.borrow_mut().1 = 5;
    if let Some(x) = h.o.borrow_mut().as_mut() {
        *x += 1;
    }
    println!("{:?} {:?}", a.borrow(), h.o.borrow());
    let c = Rc::new(Cell::new((1, 1)));
    let d = c.clone();
    d.set((2, c.get().1 + 1));
    println!("{:?}", c.get());
    let f = {
        let a = a.clone();
        move |x: i32| {
            let mut g = a.borrow_mut();
            g.0 = x;
            g.0 + g.1
        }
    };
    println!("{} {:?}", f(3), a.borrow());
    let list = vec![
        Rc::new(RefCell::new((1, 'a'))),
        Rc::new(RefCell::new((2, 'b'))),
    ];
    let first = list[0].clone();
    first.borrow_mut().0 = 50;
    for r in &list {
        let mut g = r.borrow_mut();
        g.0 += 1;
    }
    println!(
        "{:?} {}",
        list[0].borrow(),
        list.iter().map(|r| r.borrow().0).sum::<i32>()
    );
}
