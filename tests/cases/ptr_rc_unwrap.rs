use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::thread;
#[derive(Debug, Clone)]
struct Node {
    v: i32,
    tags: Vec<String>,
}
fn main() {
    let r = Rc::new(RefCell::new(vec![1, 2]));
    r.borrow_mut().push(3);
    let v = Rc::try_unwrap(r).unwrap().into_inner();
    println!("{v:?}");
    let n = Rc::new(RefCell::new(5));
    *n.borrow_mut() += 1;
    println!("{}", Rc::try_unwrap(n).unwrap().into_inner());
    let m = Arc::new(Mutex::new(0));
    let hs: Vec<_> = (0..4)
        .map(|i| {
            let m = Arc::clone(&m);
            thread::spawn(move || {
                *m.lock().unwrap() += i;
            })
        })
        .collect();
    for h in hs {
        h.join().unwrap();
    }
    let total = Arc::try_unwrap(m).unwrap().into_inner().unwrap();
    println!("{total}");
    let mut a = Rc::new(Node {
        v: 1,
        tags: vec!["x".into()],
    });
    let b = Rc::clone(&a);
    Rc::make_mut(&mut a).v = 10;
    Rc::make_mut(&mut a).tags.push("y".into());
    println!("{:?} {:?}", a, b);
    let mut k = Rc::new(5);
    let k2 = k.clone();
    *Rc::make_mut(&mut k) += 1;
    println!("{k} {k2}");
    let mut l = Rc::new(vec![1, 2, 3]);
    let l2 = Rc::clone(&l);
    let lm = Rc::make_mut(&mut l);
    lm.push(4);
    lm[0] = 9;
    println!("{l:?} {l2:?}");
    let s = Rc::new(String::from("abc"));
    let t = Rc::try_unwrap(s).unwrap_or_else(|s| (*s).clone());
    println!("{t}");
    let s = Rc::new(vec![4, 5]);
    let s2 = s.clone();
    let mut owned = Rc::unwrap_or_clone(s);
    owned.push(6);
    println!("{owned:?} {s2:?}");
    let mut u = Rc::new(Node { v: 3, tags: vec![] });
    Rc::get_mut(&mut u).unwrap().v += 1;
    println!("{}", u.v);
    let o = Rc::new(Node {
        v: 30,
        tags: vec![],
    });
    println!("{}", Rc::try_unwrap(o).ok().unwrap().v);
}
