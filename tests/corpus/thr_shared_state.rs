use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::thread;

struct Inventory {
    stock: Mutex<HashMap<String, u32>>,
    sold: AtomicUsize,
    prices: RwLock<HashMap<String, u32>>,
}

impl Inventory {
    fn new() -> Self {
        let mut stock = HashMap::new();
        stock.insert("apple".to_string(), 10);
        stock.insert("pear".to_string(), 4);
        let mut prices = HashMap::new();
        prices.insert("apple".to_string(), 3);
        prices.insert("pear".to_string(), 5);
        Inventory {
            stock: Mutex::new(stock),
            sold: AtomicUsize::new(0),
            prices: RwLock::new(prices),
        }
    }

    fn buy(&self, item: &str, qty: u32) -> Result<u32, String> {
        let mut stock = self.stock.lock().unwrap();
        let have = stock.get_mut(item).ok_or(format!("no {item}"))?;
        if *have < qty {
            return Err(format!("only {} {item} left", have));
        }
        *have -= qty;
        self.sold.fetch_add(qty as usize, Ordering::SeqCst);
        let price = self.prices.read().unwrap()[item];
        Ok(price * qty)
    }
}

fn main() {
    let inv = Arc::new(Inventory::new());
    let orders = vec![
        ("apple", 3),
        ("pear", 2),
        ("apple", 4),
        ("kiwi", 1),
        ("pear", 5),
        ("apple", 2),
    ];
    let handles: Vec<_> = orders
        .into_iter()
        .enumerate()
        .map(|(i, (item, qty))| {
            let inv = Arc::clone(&inv);
            thread::spawn(move || (i, inv.buy(item, qty)))
        })
        .collect();
    let mut results: Vec<(usize, Result<u32, String>)> =
        handles.into_iter().map(|h| h.join().unwrap()).collect();
    results.sort_by_key(|r| r.0);
    let mut revenue = 0;
    let mut failures = 0;
    for (_, r) in &results {
        match r {
            Ok(p) => revenue += p,
            Err(_) => failures += 1,
        }
    }
    println!("revenue {revenue} failures {failures}");
    println!("sold {}", inv.sold.load(Ordering::SeqCst));
    inv.prices.write().unwrap().insert("apple".to_string(), 4);
    let left: u32 = inv.stock.lock().unwrap().values().sum();
    println!("left {left} apple price {}", inv.prices.read().unwrap()["apple"]);
    match inv.buy("kiwi", 1) {
        Ok(_) => println!("kiwi?"),
        Err(e) => println!("error: {e}"),
    }
}
