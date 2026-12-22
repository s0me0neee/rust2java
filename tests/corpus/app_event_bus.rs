use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

#[derive(Debug, Clone)]
enum Event {
    Click { x: i32, y: i32 },
    Key(char),
    Tick(u32),
}

impl Event {
    fn kind(&self) -> &'static str {
        match self {
            Event::Click { .. } => "click",
            Event::Key(_) => "key",
            Event::Tick(_) => "tick",
        }
    }
}

struct Bus {
    handlers: BTreeMap<&'static str, Vec<Box<dyn FnMut(&Event)>>>,
    sent: usize,
}

impl Bus {
    fn new() -> Self {
        Bus { handlers: BTreeMap::new(), sent: 0 }
    }
    fn on(&mut self, kind: &'static str, h: impl FnMut(&Event) + 'static) {
        self.handlers.entry(kind).or_default().push(Box::new(h));
    }
    fn emit(&mut self, e: Event) -> usize {
        self.sent += 1;
        match self.handlers.get_mut(e.kind()) {
            Some(hs) => {
                for h in hs.iter_mut() {
                    h(&e);
                }
                hs.len()
            }
            None => 0,
        }
    }
}

fn main() {
    let typed = Rc::new(RefCell::new(String::new()));
    let clicks = Rc::new(RefCell::new(Vec::new()));
    let mut bus = Bus::new();
    let t = Rc::clone(&typed);
    bus.on("key", move |e| {
        if let Event::Key(c) = e {
            t.borrow_mut().push(*c);
        }
    });
    let c = Rc::clone(&clicks);
    bus.on("click", move |e| {
        if let Event::Click { x, y } = e {
            c.borrow_mut().push((*x, *y));
        }
    });
    let mut ticks = 0;
    let total = Rc::new(RefCell::new(0u32));
    let tot = total.clone();
    bus.on("tick", move |e| {
        if let Event::Tick(n) = e {
            ticks += 1;
            *tot.borrow_mut() += n * ticks;
        }
    });
    bus.on("key", |e| println!("saw {:?}", e));
    let events = vec![
        Event::Key('h'),
        Event::Click { x: 1, y: 2 },
        Event::Tick(5),
        Event::Key('i'),
        Event::Tick(7),
        Event::Click { x: -3, y: 4 },
    ];
    let reached: Vec<usize> = events.into_iter().map(|e| bus.emit(e)).collect();
    println!("reached {:?} sent {}", reached, bus.sent);
    println!("typed {:?} clicks {:?} total {}", typed.borrow(), clicks.borrow(), total.borrow());
    let kinds: Vec<&&str> = bus.handlers.keys().collect();
    println!("kinds {:?}", kinds);
}
