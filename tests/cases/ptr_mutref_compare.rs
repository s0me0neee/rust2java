#[derive(Debug)] struct List<T> { v: Vec<T> }
impl<T> List<T> { fn new() -> Self { List { v: Vec::new() } } fn push(&mut self, t: T) { self.v.push(t); } fn peek(&self) -> Option<&T> { self.v.last() } fn peek_mut(&mut self) -> Option<&mut T> { self.v.last_mut() } fn pop(&mut self) -> Option<T> { self.v.pop() } }
struct Node<T> { elem: T, next: Option<Box<Node<T>>> }
struct Linked<T> { head: Option<Box<Node<T>>> }
impl<T> Linked<T> { fn push(&mut self, elem: T) { let old = self.head.take(); self.head = Some(Box::new(Node { elem, next: old })); } fn peek_mut(&mut self) -> Option<&mut T> { self.head.as_mut().map(|n| &mut n.elem) } fn second(&mut self) -> Option<&mut T> { match &mut self.head { Some(n) => match &mut n.next { Some(m) => Some(&mut m.elem), None => None }, None => None } } }
fn main() {
    let mut l = List::new(); assert_eq!(l.peek_mut(), None); l.push(1); l.push(2); l.push(3);
    assert_eq!(l.peek(), Some(&3)); assert_eq!(l.peek_mut(), Some(&mut 3)); l.peek_mut().map(|v| *v = 42); assert_eq!(l.peek(), Some(&42)); println!("{:?}", l.peek_mut()); println!("{}", l.peek_mut() == Some(&mut 42)); assert_eq!(l.pop(), Some(42));
    let mut k = Linked { head: None }; k.push(5); k.push(6); assert_eq!(k.peek_mut(), Some(&mut 6)); if let Some(x) = k.peek_mut() { *x *= 7; } if let Some(x) = k.second() { *x += 1; } println!("{:?}", k.peek_mut()); println!("{:?}", k.second());
    let mut w: List<String> = List::new(); w.push("a".into()); if let Some(s) = w.peek_mut() { s.push('b'); s.push_str("c"); } println!("{w:?}"); println!("{:?}", w.peek_mut().map(|s| s.len()));
    let r: Option<()> = w.peek_mut().map(|s| s.clear()); println!("{r:?} {w:?}"); let t = l.peek_mut().unwrap(); *t += 100; println!("{}", l.v[1]); *l.peek_mut().unwrap() = 9; println!("{:?}", l.v);
}
