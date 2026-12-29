use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicUsize, Ordering},
};
use std::thread;
#[derive(Debug, Clone, Default)]
struct Shared {
    n: Rc<Cell<i32>>,
    s: Rc<RefCell<String>>,
    o: Rc<RefCell<Option<i32>>>,
    own: Cell<i32>,
    v: Rc<RefCell<Vec<i32>>>,
}
#[derive(Debug, Clone, PartialEq, PartialOrd)]
struct Eqs {
    a: Rc<Cell<i32>>,
    b: Rc<RefCell<String>>,
}
struct Borrowed<'a> {
    c: &'a Cell<i32>,
    log: &'a RefCell<Vec<String>>,
    name: &'a str,
}
impl<'a> Borrowed<'a> {
    fn hit(&self) {
        self.c.set(self.c.get() + 1);
        self.log
            .borrow_mut()
            .push(format!("{}{}", self.name, self.c.get()));
    }
}
#[derive(Clone)]
struct Pool {
    count: Arc<Mutex<i32>>,
    hits: Arc<AtomicUsize>,
    last: Arc<Mutex<Option<String>>>,
    stats: Arc<Mutex<(u32, u32)>>,
}
impl Pool {
    fn new() -> Self {
        Pool {
            count: Arc::new(Mutex::new(0)),
            hits: Arc::new(AtomicUsize::new(0)),
            last: Arc::new(Mutex::new(None)),
            stats: Default::default(),
        }
    }
    fn work(&self, i: i32) {
        let mut c = self.count.lock().unwrap();
        *c += i;
        self.hits.fetch_add(1, Ordering::SeqCst);
        if i == 3 {
            *self.last.lock().unwrap() = Some(format!("w{i}"));
        }
        let mut s = self.stats.lock().unwrap();
        s.0 += 1;
        s.1 = s.1.max(i as u32);
    }
}
enum Msg {
    Count(Rc<Cell<i32>>),
    Named { n: Rc<RefCell<i32>>, tag: char },
}
fn apply(m: &Msg) {
    match m {
        Msg::Count(c) => c.set(c.get() * 2),
        Msg::Named { n, tag } => {
            *n.borrow_mut() += *tag as i32;
        }
    }
}
struct Node {
    val: Rc<RefCell<i32>>,
    next: Option<Box<Node>>,
}
fn sum(n: &Node) -> i32 {
    *n.val.borrow() + n.next.as_ref().map_or(0, |x| sum(x))
}
fn main() {
    let a = Shared::default();
    let b = a.clone();
    a.n.set(5);
    a.s.borrow_mut().push_str("hi");
    *a.o.borrow_mut() = Some(2);
    a.own.set(9);
    a.v.borrow_mut().push(1);
    println!("{:?}\n{:?}", a, b);
    let x = Eqs {
        a: Rc::new(Cell::new(1)),
        b: Rc::new(RefCell::new("q".into())),
    };
    let y = Eqs {
        a: Rc::new(Cell::new(1)),
        b: Rc::new(RefCell::new("r".into())),
    };
    println!("{} {} {}", x == y, x < y, x == x.clone());
    y.b.replace("q".into());
    println!("{}", x == y);
    let c = Cell::new(0);
    let log = RefCell::new(vec![]);
    {
        let p = Borrowed {
            c: &c,
            log: &log,
            name: "p",
        };
        let q = Borrowed {
            c: &c,
            log: &log,
            name: "q",
        };
        p.hit();
        q.hit();
        p.hit();
    }
    println!("{} {:?}", c.get(), log.borrow());
    let pool = Pool::new();
    let hs: Vec<_> = (1..=4)
        .map(|i| {
            let p = pool.clone();
            thread::spawn(move || p.work(i))
        })
        .collect();
    for h in hs {
        h.join().unwrap();
    }
    println!(
        "{} {} {:?} {:?}",
        pool.count.lock().unwrap(),
        pool.hits.load(Ordering::SeqCst),
        pool.last.lock().unwrap(),
        pool.stats.lock().unwrap()
    );
    let n = Rc::new(Cell::new(4));
    let m = Msg::Count(n.clone());
    apply(&m);
    apply(&m);
    let k = Rc::new(RefCell::new(1));
    apply(&Msg::Named {
        n: Rc::clone(&k),
        tag: 'A',
    });
    println!("{} {}", n.get(), k.borrow());
    let v = Rc::new(RefCell::new(3));
    let list = Node {
        val: v.clone(),
        next: Some(Box::new(Node {
            val: Rc::new(RefCell::new(4)),
            next: Some(Box::new(Node {
                val: v.clone(),
                next: None,
            })),
        })),
    };
    *v.borrow_mut() = 10;
    println!("{}", sum(&list));
    if let Some(n) = &list.next {
        *n.val.borrow_mut() -= 1;
    }
    println!("{}", sum(&list));
}
