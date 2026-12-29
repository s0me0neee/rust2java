use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex, RwLock};
#[derive(Debug, Clone, Copy, PartialEq)]
struct P {
    x: i32,
    y: i32,
}
#[derive(Debug, Clone, PartialEq)]
enum St {
    Idle,
    Run(u32),
}
fn main() {
    let m = Mutex::new((0i32, 0i32));
    {
        let mut g = m.lock().unwrap();
        *g = (3, 4);
    }
    println!("{:?}", m.lock().unwrap());
    let r = RwLock::new((0i32, 0i32));
    {
        let mut g = r.write().unwrap();
        if g.0 < 5 {
            *g = (5, 6);
        }
        g.1 += 1;
    }
    println!("{:?}", r.read().unwrap());
    let c = RefCell::new((0i32, 0i32));
    {
        let mut g = c.borrow_mut();
        g.0 += 7;
    }
    println!("{:?}", c.borrow());
    let a = Arc::new(Mutex::new((0i32, String::new())));
    {
        let mut g = a.lock().unwrap();
        g.0 = 1;
        g.1.push('z');
        *g = (g.0 + 1, format!("{}!", g.1));
    }
    println!("{:?}", a.lock().unwrap());
    let rc = Rc::new(RefCell::new((1i32, 2i32)));
    let rc2 = Rc::clone(&rc);
    {
        let mut g = rc2.borrow_mut();
        *g = (g.1, g.0);
    }
    println!("{:?}", rc.borrow());
    let p = Mutex::new(P { x: 1, y: 2 });
    {
        let mut g = p.lock().unwrap();
        *g = P { x: g.y, y: 9 };
        g.x += 1;
    }
    println!("{:?}", p.lock().unwrap());
    let s = RefCell::new(St::Idle);
    {
        let mut g = s.borrow_mut();
        if *g == St::Idle {
            *g = St::Run(1);
        }
    }
    println!("{:?}", s.borrow());
    let o = RefCell::new(None::<i32>);
    {
        let mut g = o.borrow_mut();
        *g = Some(4);
    }
    println!("{:?}", o.borrow());
    let n = Mutex::new(5i32);
    {
        let mut g = n.lock().unwrap();
        *g += 1;
        *g = *g * 2;
    }
    println!("{}", n.lock().unwrap());
    let st = Mutex::new(String::from("a"));
    {
        let mut g = st.lock().unwrap();
        *g = format!("{}b", g);
        g.push('c');
    }
    println!("{}", st.lock().unwrap());
    let v = RefCell::new(vec![1, 2]);
    {
        let mut g = v.borrow_mut();
        *g = vec![9];
        g.push(8);
    }
    println!("{:?}", v.borrow());
}
