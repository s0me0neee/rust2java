#[derive(Debug)]
enum Tree { Leaf, Node(Box<Tree>, i32, Box<Tree>) }
impl Tree {
    fn insert(&mut self, v: i32) -> bool { match self { Tree::Leaf => { *self = Tree::Node(Box::new(Tree::Leaf), v, Box::new(Tree::Leaf)); true } Tree::Node(l, x, r) => { if v == *x { false } else if v < *x { l.insert(v) } else { r.insert(v) } } } }
    fn sum(&self) -> i32 { match self { Tree::Leaf => 0, Tree::Node(l, x, r) => l.sum() + x + r.sum() } }
    fn bump(&mut self) { if let Tree::Node(l, x, r) = self { *x += 1; l.bump(); r.bump(); } }
    fn min_mut(&mut self) -> Option<&mut i32> { match self { Tree::Leaf => None, Tree::Node(l, x, _) => { if let Tree::Leaf = **l { Some(x) } else { l.min_mut() } } } }
    fn pop_min(&mut self) -> Option<i32> { match self { Tree::Leaf => None, Tree::Node(l, x, r) => { if let Some(v) = l.pop_min() { Some(v) } else { let v = *x; let rest = std::mem::replace(&mut **r, Tree::Leaf); *self = rest; Some(v) } } } }
}
#[derive(Debug, Clone)]
enum List<T> { Nil, Cons(T, Box<List<T>>) }
impl<T: Clone> List<T> {
    fn push(&mut self, v: T) { match self { List::Nil => *self = List::Cons(v, Box::new(List::Nil)), List::Cons(_, next) => next.push(v) } }
    fn push_loop(&mut self, v: T) { let mut cur = self; while let List::Cons(_, next) = cur { cur = next; } *cur = List::Cons(v, Box::new(List::Nil)); }
    fn pop(&mut self) -> Option<T> { match std::mem::replace(self, List::Nil) { List::Nil => None, List::Cons(v, next) => { *self = *next; Some(v) } } }
    fn set(&mut self, i: usize, v: T) { if let List::Cons(x, next) = self { if i == 0 { *x = v; } else { next.set(i - 1, v); } } }
    fn len(&self) -> usize { match self { List::Nil => 0, List::Cons(_, n) => 1 + n.len() } }
}
fn main() {
    let mut t = Tree::Leaf; for v in [5, 2, 8, 1, 9, 2] { print!("{} ", t.insert(v)); } println!("{}", t.sum()); t.bump(); println!("{} {t:?}", t.sum());
    if let Some(m) = t.min_mut() { *m = -5; } println!("{}", t.sum()); println!("{:?} {:?}", t.pop_min(), t.pop_min()); println!("{}", t.sum());
    let mut l = List::Nil; l.push(1); l.push(2); l.push(3); l.push_loop(4); println!("{} {l:?}", l.len()); l.set(1, 20); println!("{:?} {:?} {}", l.pop(), l.pop(), l.len());
    let mut s: List<String> = List::Nil; s.push("a".to_string()); s.push("b".to_string()); s.set(0, "z".to_string()); println!("{s:?}");
}
