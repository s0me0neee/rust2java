use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::Mutex;

struct Bank {
    accounts: Vec<Mutex<i64>>,
}

fn main() {
    let v: Vec<Cell<i32>> = vec![Cell::new(1), Cell::new(2)];
    v[0].set(5);
    for c in &v {
        c.set(c.get() + 1);
    }
    println!("{}", v.iter().map(|c| c.get()).sum::<i32>());

    let bank = Bank {
        accounts: vec![Mutex::new(1), Mutex::new(2)],
    };
    *bank.accounts[0].lock().unwrap() += 4;
    {
        let mut g = bank.accounts[1].lock().unwrap();
        *g = 9;
    }
    let total: i64 = bank.accounts.iter().map(|m| *m.lock().unwrap()).sum();
    println!("{total}");

    let grid: [[Cell<i32>; 2]; 2] = Default::default();
    grid[1][0].set(4);
    println!("{}", grid[1][0].get() + grid[0][0].get());

    let mut m: HashMap<&str, RefCell<i32>> = HashMap::new();
    m.insert("a", RefCell::new(1));
    *m["a"].borrow_mut() += 2;
    if let Some(c) = m.get("a") {
        *c.borrow_mut() *= 5;
    }
    println!("{}", m["a"].borrow());

    let one = Cell::new(1);
    let both = [&one, &one];
    both[0].set(5);
    println!("{}", both[1].get());
    let flags: Vec<Cell<bool>> = (0..3).map(|_| Cell::new(false)).collect();
    flags[1].set(true);
    println!("{}", flags.iter().filter(|c| c.get()).count());
}
