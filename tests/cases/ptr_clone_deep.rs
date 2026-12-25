use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::rc::Rc;
#[derive(Debug, Clone, PartialEq)]
struct P {
    x: i32,
}
#[derive(Debug, Clone)]
enum E {
    A(Vec<i32>),
    B { p: P },
    C,
}
#[derive(Debug, Clone)]
struct Big {
    m: BTreeMap<i32, Vec<i32>>,
    t: (Vec<i32>, i32),
    q: VecDeque<P>,
    e: E,
    b: Box<P>,
    s: Rc<RefCell<Vec<i32>>>,
    o: Option<P>,
    n: [P; 2],
}
fn main() {
    let mut m: BTreeMap<String, Vec<i32>> = BTreeMap::new();
    m.insert("a".into(), vec![1]);
    let mut m2 = m.clone();
    m2.get_mut("a").unwrap().push(2);
    println!("{:?} {:?}", m, m2);
    let mut h: HashMap<i32, P> = HashMap::new();
    h.insert(1, P { x: 1 });
    let mut h2 = h.clone();
    h2.get_mut(&1).unwrap().x = 5;
    println!("{:?} {:?}", h[&1], h2[&1]);
    let o = Some(vec![1]);
    let mut o2 = o.clone();
    o2.as_mut().unwrap().push(2);
    println!("{:?} {:?}", o, o2);
    let t = (vec![1], P { x: 1 });
    let mut t2 = t.clone();
    t2.0.push(2);
    t2.1.x = 7;
    println!("{:?} {:?}", t, t2);
    let v = vec![(1, vec![1]), (2, vec![])];
    let mut v2 = v.clone();
    v2[0].1.push(9);
    println!("{:?} {:?}", v, v2);
    let g = vec![vec![P { x: 1 }]];
    let mut g2 = g.clone();
    g2[0][0].x = 3;
    println!("{:?} {:?}", g, g2);
    let e = E::A(vec![1]);
    let mut e2 = e.clone();
    if let E::A(v) = &mut e2 {
        v.push(2);
    }
    println!("{:?} {:?}", e, e2);
    let f = E::B { p: P { x: 1 } };
    let mut f2 = f.clone();
    if let E::B { p } = &mut f2 {
        p.x = 2;
    }
    println!("{:?} {:?} {:?}", f, f2, E::C.clone());
    let big = Big {
        m: BTreeMap::from([(1, vec![1])]),
        t: (vec![1], 1),
        q: VecDeque::from(vec![P { x: 1 }]),
        e,
        b: Box::new(P { x: 1 }),
        s: Rc::new(RefCell::new(vec![1])),
        o: Some(P { x: 1 }),
        n: [P { x: 1 }, P { x: 2 }],
    };
    let mut c = big.clone();
    c.m.get_mut(&1).unwrap().push(2);
    c.t.0.push(2);
    c.q[0].x = 2;
    c.b.x = 2;
    c.s.borrow_mut().push(2);
    c.o.as_mut().unwrap().x = 2;
    c.n[0].x = 9;
    if let E::A(v) = &mut c.e {
        v.push(2);
    }
    println!("{:?}\n{:?}", big, c);
    let rs = vec![Rc::new(RefCell::new(P { x: 1 }))];
    let rs2 = rs.clone();
    rs2[0].borrow_mut().x = 4;
    println!("{:?}", rs[0].borrow().x);
    let k = vec![P { x: 1 }; 3];
    let mut k2 = k.to_vec();
    k2[0].x = 8;
    println!("{:?} {:?}", k, k2);
}
