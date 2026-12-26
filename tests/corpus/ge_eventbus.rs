use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::{Rc, Weak};

#[derive(Debug, Clone, PartialEq)]
enum Event {
    Key(char),
    Click { x: i32, y: i32 },
    Resize(u32, u32),
    Quit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct HandlerId(u64);

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
enum Flow {
    Continue,
    Stop,
}

type Handler = Box<dyn FnMut(&Event) -> Flow>;

#[derive(Default)]
struct Bus {
    handlers: BTreeMap<(i32, HandlerId), Handler>,
    next: u64,
    delivered: usize,
}

impl Bus {
    fn subscribe<F>(&mut self, priority: i32, f: F) -> HandlerId
    where
        F: FnMut(&Event) -> Flow + 'static,
    {
        let id = HandlerId(self.next);
        self.next += 1;
        self.handlers.insert((-priority, id), Box::new(f));
        id
    }

    fn unsubscribe(&mut self, id: HandlerId) -> bool {
        let before = self.handlers.len();
        self.handlers.retain(|&(_, h), _| h != id);
        self.handlers.len() < before
    }

    fn publish(&mut self, event: Event) -> Flow {
        for handler in self.handlers.values_mut() {
            self.delivered += 1;
            if handler(&event) == Flow::Stop {
                return Flow::Stop;
            }
        }
        Flow::Continue
    }
}

struct Widget {
    name: String,
    clicks: u32,
    parent: Weak<RefCell<Widget>>,
    children: Vec<Rc<RefCell<Widget>>>,
}

impl Widget {
    fn new(name: &str) -> Rc<RefCell<Widget>> {
        Rc::new(RefCell::new(Widget { name: name.to_string(), clicks: 0, parent: Weak::new(), children: vec![] }))
    }

    fn path(&self) -> String {
        match self.parent.upgrade() {
            Some(p) => format!("{}/{}", p.borrow().path(), self.name),
            None => self.name.clone(),
        }
    }
}

fn adopt(parent: &Rc<RefCell<Widget>>, child: &Rc<RefCell<Widget>>) {
    child.borrow_mut().parent = Rc::downgrade(parent);
    parent.borrow_mut().children.push(Rc::clone(child));
}

fn bubble(widget: &Rc<RefCell<Widget>>) {
    let mut current = Some(Rc::clone(widget));
    while let Some(w) = current {
        w.borrow_mut().clicks += 1;
        current = w.borrow().parent.upgrade();
    }
}

fn dump(widget: &Rc<RefCell<Widget>>, depth: usize) {
    let w = widget.borrow();
    println!("{:indent$}{} ({} clicks) at {}", "", w.name, w.clicks, w.path(), indent = depth * 2);
    for c in &w.children {
        dump(c, depth + 1);
    }
}

fn main() {
    let window = Widget::new("window");
    let panel = Widget::new("panel");
    let button = Widget::new("button");
    adopt(&window, &panel);
    adopt(&panel, &button);

    let log = Rc::new(RefCell::new(Vec::<String>::new()));
    let mut bus = Bus::default();

    let sink = log.clone();
    let logger = bus.subscribe(0, move |e| {
        sink.borrow_mut().push(format!("{e:?}"));
        Flow::Continue
    });
    let target = Rc::clone(&button);
    let win = window.clone();
    bus.subscribe(5, move |e| {
        if let Event::Click { x, y } = e {
            bubble(if x + y < 100 { &target } else { &win });
        }
        Flow::Continue
    });
    let mut typed = String::new();
    let words = log.clone();
    bus.subscribe(10, move |e| match e {
        Event::Key(' ') => {
            words.borrow_mut().push(format!("word {typed}"));
            typed.clear();
            Flow::Stop
        }
        Event::Key(c) => {
            typed.push(*c);
            Flow::Stop
        }
        _ => Flow::Continue,
    });

    for c in "hi you ".chars() {
        bus.publish(Event::Key(c));
    }
    let flows: Vec<Flow> = [Event::Click { x: 3, y: 4 }, Event::Resize(80, 24), Event::Click { x: 200, y: 1 }]
        .into_iter()
        .map(|e| bus.publish(e))
        .collect();
    println!("{flows:?} delivered {}", bus.delivered);
    println!("{} {}", bus.unsubscribe(logger), bus.unsubscribe(logger));
    bus.publish(Event::Quit);
    println!("{:?}", log.borrow());
    dump(&window, 0);
}
