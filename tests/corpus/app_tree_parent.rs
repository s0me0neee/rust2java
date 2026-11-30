use std::cell::RefCell;
use std::rc::{Rc, Weak};

struct Node {
    name: String,
    parent: RefCell<Weak<Node>>,
    children: RefCell<Vec<Rc<Node>>>,
}

impl Node {
    fn new(name: &str) -> Rc<Node> {
        Rc::new(Node {
            name: name.to_string(),
            parent: RefCell::new(Weak::new()),
            children: RefCell::new(Vec::new()),
        })
    }
}

fn adopt(parent: &Rc<Node>, child: Rc<Node>) {
    *child.parent.borrow_mut() = Rc::downgrade(parent);
    parent.children.borrow_mut().push(child);
}

fn path(node: &Rc<Node>) -> String {
    let mut parts = vec![node.name.clone()];
    let mut cur = node.parent.borrow().upgrade();
    while let Some(p) = cur {
        parts.push(p.name.clone());
        cur = p.parent.borrow().upgrade();
    }
    parts.reverse();
    parts.join("/")
}

fn depth_first(node: &Rc<Node>, depth: usize, out: &mut Vec<String>) {
    out.push(format!("{}{}", "  ".repeat(depth), node.name));
    for c in node.children.borrow().iter() {
        depth_first(c, depth + 1, out);
    }
}

fn leaves(node: &Rc<Node>) -> Vec<String> {
    let kids = node.children.borrow();
    if kids.is_empty() {
        return vec![node.name.clone()];
    }
    kids.iter().flat_map(leaves).collect()
}

fn main() {
    let root = Node::new("root");
    let src = Node::new("src");
    let lib = Node::new("lib.rs");
    let main_rs = Node::new("main.rs");
    let docs = Node::new("docs");
    adopt(&root, src.clone());
    adopt(&root, docs.clone());
    adopt(&src, lib.clone());
    adopt(&src, main_rs.clone());
    adopt(&docs, Node::new("guide.md"));

    let mut lines = Vec::new();
    depth_first(&root, 0, &mut lines);
    println!("{}", lines.join("\n"));
    println!("{}", path(&main_rs));
    println!("{:?}", leaves(&root));
    println!("root has parent: {}", root.parent.borrow().upgrade().is_some());
    let parent_name = lib.parent.borrow().upgrade().map(|p| p.name.clone());
    println!("lib parent: {:?}", parent_name);
    println!("src children: {}", src.children.borrow().len());
}
