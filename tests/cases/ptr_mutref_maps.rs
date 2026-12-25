struct Node { val: i32, tag: String, next: Option<Box<Node>> }
impl Node { fn val_mut(&mut self) -> Option<&mut i32> { if self.val > 0 { Some(&mut self.val) } else { None } } }
struct L { head: Option<Box<Node>>, v: Vec<i32> }
impl L {
    fn first(&mut self) -> Option<&mut i32> { self.head.as_mut().map(|n| &mut n.val) }
    fn tag(&mut self) -> Option<&mut String> { self.head.as_mut().and_then(|n| if n.val > 1 { Some(&mut n.tag) } else { None }) }
    fn second(&mut self) -> Option<&mut i32> { self.head.as_mut().and_then(|n| n.next.as_mut()).map(|n| { println!("at {}", n.val); &mut n.val }) }
    fn pos(&mut self) -> Option<&mut i32> { self.head.as_deref_mut().and_then(Node::val_mut) }
    fn at(&mut self, i: usize) -> Result<&mut i32, String> { self.v.get_mut(i).ok_or_else(|| format!("no {i}")) }
    fn last(&mut self) -> Option<&mut i32> { let mut cur = self.head.as_mut()?; while cur.next.is_some() { cur = cur.next.as_mut().unwrap(); } Some(&mut cur.val) }
    fn find(&mut self, t: &str) -> Option<&mut i32> { let mut cur = self.head.as_mut(); while let Some(n) = cur { if n.tag == t { return Some(&mut n.val); } cur = n.next.as_mut(); } None }
}
fn run(l: &mut L) -> Result<i32, String> { *l.at(0)? += 4; let x = l.at(1)?; *x *= 3; let y = *x; l.at(7).map(|z| *z)?; Ok(y) }
fn main() {
    let mut l = L { head: Some(Box::new(Node { val: 2, tag: "a".into(), next: Some(Box::new(Node { val: 5, tag: "b".into(), next: None })) })), v: vec![1, 2] };
    if let Some(x) = l.first() { *x += 1; } if let Some(t) = l.tag() { t.push_str("zz"); } if let Some(x) = l.second() { *x -= 9; } if let Some(x) = l.pos() { *x *= 2; }
    if let Some(x) = l.last() { *x -= 1; } if let Some(x) = l.find("b") { *x -= 1; } println!("{}", l.find("q").is_none());
    let n = l.head.as_ref().unwrap(); println!("{} {} {}", n.val, n.tag, n.next.as_ref().unwrap().val); println!("{:?} {:?}", run(&mut l), l.v);
    if let Some(x) = l.head.as_mut().map(|n| &mut n.val) { *x = 77; } println!("{}", l.first().map(|x| *x + 1).unwrap_or(0));
}
