use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashSet, VecDeque};
use std::rc::Rc;
#[derive(Debug, Clone, PartialEq, Default)]
struct P {
    x: i32,
    y: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Q {
    a: i32,
    b: i32,
}
fn r1(c: &RefCell<P>) -> P {
    c.replace(P {
        x: 9,
        y: "n".into(),
    })
}
fn r2(c: &Cell<Q>) {
    let q = c.get();
    c.set(Q { a: q.b, b: q.a + 1 });
}
fn r3(a: &RefCell<P>, b: &RefCell<P>) {
    a.swap(b);
}
fn r4(c: &RefCell<Vec<i32>>) -> Vec<i32> {
    c.take()
}
fn r5(m: &RefCell<BTreeMap<i32, i32>>, q: &RefCell<VecDeque<i32>>, s: &RefCell<HashSet<i32>>) {
    *m.borrow_mut() = BTreeMap::from([(1, 2)]);
    *q.borrow_mut() = VecDeque::from(vec![3, 4]);
    *s.borrow_mut() = [5].into_iter().collect();
}
fn r6(c: &Cell<Q>) -> Q {
    c.replace(Q { a: 0, b: 0 })
}
struct Own {
    p: RefCell<P>,
    v: RefCell<Vec<i32>>,
    q: Cell<Q>,
}
impl Own {
    fn reset(&self) -> (P, Vec<i32>) {
        self.q.set(Q { a: 1, b: 2 });
        (self.p.take(), self.v.replace(vec![1]))
    }
}
fn main() {
    let c = RefCell::new(P::default());
    let old = r1(&c);
    println!("{:?} {:?}", old, c.borrow());
    let q = Cell::new(Q { a: 1, b: 2 });
    r2(&q);
    println!("{:?}", q.get());
    let was = r6(&q);
    println!("{:?} {:?}", was, q.get());
    let d = RefCell::new(P {
        x: 5,
        y: "d".into(),
    });
    r3(&c, &d);
    println!("{:?} {:?}", c.borrow(), d.borrow());
    let v = RefCell::new(vec![1, 2]);
    let t = r4(&v);
    v.borrow_mut().push(7);
    println!("{:?} {:?}", t, v.borrow());
    let (m, dq, s) = (
        RefCell::new(BTreeMap::new()),
        RefCell::new(VecDeque::new()),
        RefCell::new(HashSet::new()),
    );
    r5(&m, &dq, &s);
    println!("{:?} {:?} {:?}", m.borrow(), dq.borrow(), s.borrow());
    let o = Own {
        p: RefCell::new(P {
            x: 3,
            y: "o".into(),
        }),
        v: RefCell::new(vec![8]),
        q: Cell::new(Q::default()),
    };
    println!("{:?}", o.reset());
    println!("{:?} {:?} {:?}", o.p.borrow(), o.v.borrow(), o.q.get());
    let a = Rc::new(RefCell::new(P {
        x: 1,
        y: String::new(),
    }));
    let b = a.clone();
    let prev = b.replace(P {
        x: 2,
        y: "z".into(),
    });
    a.borrow_mut().x += 10;
    println!("{:?} {:?} {:?}", prev, a.borrow(), b.borrow());
    let got = Rc::clone(&a).take();
    println!("{:?} {:?}", got, b.borrow());
}
