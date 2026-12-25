#[derive(Debug)]
struct Node { v: i32, next: Option<Box<Node>> }
#[derive(Default, Debug)]
struct List { head: Option<Box<Node>>, len: usize }
impl List {
    fn push_back(&mut self, v: i32) {
        let mut cur = &mut self.head;
        while let Some(node) = cur { cur = &mut node.next; }
        *cur = Some(Box::new(Node { v, next: None }));
        self.len += 1;
    }
    fn remove(&mut self, v: i32) -> bool {
        let mut cur = &mut self.head;
        loop {
            match cur {
                None => return false,
                Some(node) if node.v == v => { *cur = node.next.take(); self.len -= 1; return true; }
                Some(node) => cur = &mut node.next,
            }
        }
    }
    fn insert_sorted(&mut self, v: i32) {
        let mut cur = &mut self.head;
        while cur.as_ref().is_some_and(|n| n.v < v) { cur = &mut cur.as_mut().unwrap().next; }
        let rest = cur.take();
        *cur = Some(Box::new(Node { v, next: rest }));
        self.len += 1;
    }
    fn items(&self) -> Vec<i32> { let mut out = vec![]; let mut c = &self.head; while let Some(n) = c { out.push(n.v); c = &n.next; } out }
}
fn main() {
    let mut l = List::default();
    for v in [5, 1, 4] { l.push_back(v); }
    println!("{:?} {}", l.items(), l.len);
    l.insert_sorted(3); l.insert_sorted(9); println!("{:?}", l.items());
    println!("{} {}", l.remove(4), l.remove(100)); println!("{:?} {}", l.items(), l.len);
    println!("{}", l.remove(5)); println!("{:?}", l.items());
}
