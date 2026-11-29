use std::cell::RefCell;
use std::rc::Rc;

#[derive(Debug)]
struct Node {
    name: String,
    size: u64,
    children: Vec<Rc<RefCell<Node>>>,
}

impl Node {
    fn new(name: &str, size: u64) -> Rc<RefCell<Node>> {
        Rc::new(RefCell::new(Node { name: name.to_string(), size, children: vec![] }))
    }
}

fn add_child(parent: &Rc<RefCell<Node>>, child: Rc<RefCell<Node>>) {
    parent.borrow_mut().children.push(child);
}

fn total(node: &Rc<RefCell<Node>>) -> u64 {
    let n = node.borrow();
    n.size + n.children.iter().map(total).sum::<u64>()
}

fn print_tree(node: &Rc<RefCell<Node>>, depth: usize, out: &mut Vec<String>) {
    let n = node.borrow();
    out.push(format!("{}{} ({})", "  ".repeat(depth), n.name, total(node)));
    for c in &n.children {
        print_tree(c, depth + 1, out);
    }
}

fn find(node: &Rc<RefCell<Node>>, name: &str) -> Option<Rc<RefCell<Node>>> {
    if node.borrow().name == name {
        return Some(Rc::clone(node));
    }
    for c in node.borrow().children.iter() {
        if let Some(f) = find(c, name) {
            return Some(f);
        }
    }
    None
}

fn main() {
    let root = Node::new("/", 0);
    let etc = Node::new("etc", 10);
    let home = Node::new("home", 0);
    let user = Node::new("user", 250);
    add_child(&home, Rc::clone(&user));
    add_child(&root, etc.clone());
    add_child(&root, home.clone());
    add_child(&user, Node::new("notes.txt", 42));
    add_child(&etc, Node::new("hosts", 3));

    let mut lines = Vec::new();
    print_tree(&root, 0, &mut lines);
    for l in &lines {
        println!("{}", l);
    }

    // Shared ownership: growing `user` through another handle shows up from the root.
    if let Some(u) = find(&root, "user") {
        u.borrow_mut().size += 100;
        println!("user now = {}", u.borrow().size);
    }
    println!("root total after = {}", total(&root));
    println!("missing = {}", find(&root, "var").is_none());

    let log = Rc::new(RefCell::new(Vec::new()));
    let handles: Vec<Rc<RefCell<Vec<i32>>>> = (0..3).map(|_| Rc::clone(&log)).collect();
    for (i, h) in handles.iter().enumerate() {
        h.borrow_mut().push(i as i32 + 1);
    }
    println!("log = {:?} handles = {}", log.borrow(), handles.len());
}
