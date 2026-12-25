#[derive(Debug)]
struct Node { key: i32, left: Option<Box<Node>>, right: Option<Box<Node>> }
#[derive(Default)]
struct Tree { root: Option<Box<Node>> }
impl Tree {
    fn insert(&mut self, key: i32) -> bool {
        let mut cur = &mut self.root;
        while let Some(n) = cur {
            if key == n.key { return false; }
            cur = if key < n.key { &mut n.left } else { &mut n.right };
        }
        *cur = Some(Box::new(Node { key, left: None, right: None }));
        true
    }
    fn walk(n: &Option<Box<Node>>, out: &mut Vec<i32>) { if let Some(n) = n { Self::walk(&n.left, out); out.push(n.key); Self::walk(&n.right, out); } }
    fn insert_rec(node: &mut Option<Box<Node>>, key: i32) {
        match node { None => *node = Some(Box::new(Node { key, left: None, right: None })), Some(n) => if key < n.key { Self::insert_rec(&mut n.left, key) } else { Self::insert_rec(&mut n.right, key) } }
    }
}
fn main() {
    let mut t = Tree::default();
    for k in [5, 2, 8, 2, 9, 1] { print!("{} ", t.insert(k)); } println!();
    Tree::insert_rec(&mut t.root, 7); let mut v = vec![]; Tree::walk(&t.root, &mut v); println!("{v:?}");
}
