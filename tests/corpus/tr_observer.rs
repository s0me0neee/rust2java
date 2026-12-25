use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

trait Observer {
    fn id(&self) -> u32;
    fn notify(&self, topic: &str, price: i64);
}

struct Threshold {
    id: u32,
    limit: i64,
    hits: Cell<u32>,
}

struct History {
    id: u32,
    seen: RefCell<Vec<(String, i64)>>,
    parent: Weak<Exchange>,
}

struct Exchange {
    name: String,
    observers: RefCell<Vec<Weak<dyn Observer>>>,
    ticks: Cell<usize>,
}

impl Observer for Threshold {
    fn id(&self) -> u32 {
        self.id
    }
    fn notify(&self, topic: &str, price: i64) {
        if price > self.limit {
            self.hits.set(self.hits.get() + 1);
            println!("  #{}: {topic} above {} at {price}", self.id, self.limit);
        }
    }
}

impl Observer for History {
    fn id(&self) -> u32 {
        self.id
    }
    fn notify(&self, topic: &str, price: i64) {
        let source = self.parent.upgrade().map(|p| p.name.clone()).unwrap_or_else(|| "?".to_string());
        self.seen.borrow_mut().push((format!("{source}/{topic}"), price));
    }
}

impl Exchange {
    fn new(name: &str) -> Rc<Self> {
        Rc::new(Exchange { name: name.to_string(), observers: RefCell::default(), ticks: Cell::new(0) })
    }

    fn subscribe(&self, observer: &Rc<dyn Observer>) {
        self.observers.borrow_mut().push(Rc::downgrade(observer));
    }

    fn unsubscribe(&self, id: u32) -> bool {
        let mut observers = self.observers.borrow_mut();
        let before = observers.len();
        observers.retain(|o| o.upgrade().map_or(false, |o| o.id() != id));
        observers.len() < before
    }

    fn publish(&self, topic: &str, price: i64) {
        self.ticks.set(self.ticks.get() + 1);
        for observer in self.observers.borrow().iter() {
            if let Some(o) = observer.upgrade() {
                o.notify(topic, price);
            }
        }
    }
}

fn main() {
    let nyse = Exchange::new("nyse");
    let low = Rc::new(Threshold { id: 1, limit: 50, hits: Cell::new(0) });
    let high = Rc::new(Threshold { id: 2, limit: 100, hits: Cell::new(0) });
    let history = Rc::new(History { id: 3, seen: RefCell::new(Vec::new()), parent: Rc::downgrade(&nyse) });

    let subscribers: Vec<Rc<dyn Observer>> = vec![low.clone(), high.clone(), history.clone()];
    for s in &subscribers {
        nyse.subscribe(s);
    }
    for (i, price) in [40, 60, 120].into_iter().enumerate() {
        println!("tick {i}");
        nyse.publish(if i % 2 == 0 { "ACME" } else { "INIT" }, price);
    }
    println!("removed {} / {}", nyse.unsubscribe(2), nyse.unsubscribe(9));
    nyse.publish("ACME", 500);
    println!("low {} high {} ticks {}", low.hits.get(), high.hits.get(), nyse.ticks.get());
    println!("{:?}", history.seen.borrow());
    let total: i64 = history.seen.borrow().iter().map(|(_, p)| p).sum();
    println!("total {total}, observers {}", nyse.observers.borrow().len());
    history.seen.borrow_mut().retain(|(t, _)| t.ends_with("ACME"));
    println!("{}", history.seen.borrow().iter().map(|(t, p)| format!("{t}={p}")).collect::<Vec<_>>().join(";"));
}
