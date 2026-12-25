use std::collections::BTreeMap;
trait Store { fn slot(&mut self, k: usize) -> &mut i32; fn find(&mut self, k: usize) -> Option<&mut i32>; fn add(&mut self, k: usize, n: i32) { *self.slot(k) += n; } }
struct A { v: Vec<i32> } struct M { m: BTreeMap<usize, i32>, hits: u32 }
impl Store for A { fn slot(&mut self, k: usize) -> &mut i32 { if k >= self.v.len() { self.v.resize(k + 1, 0); } &mut self.v[k] } fn find(&mut self, k: usize) -> Option<&mut i32> { if k < self.v.len() { Some(&mut self.v[k]) } else { None } } }
impl Store for M { fn slot(&mut self, k: usize) -> &mut i32 { self.hits += 1; self.m.entry(k).or_default() } fn find(&mut self, k: usize) -> Option<&mut i32> { match self.m.get_mut(&k) { Some(v) => Some(v), None => None } } }
fn run(s: &mut dyn Store) { s.add(2, 5); *s.slot(2) *= 2; if let Some(x) = s.find(2) { *x += 1; } let a = *s.slot(2); println!("{a} {}", s.find(9).is_some()); }
struct Stack<T> { items: Vec<T> }
impl<T: Clone> Stack<T> { fn peek_mut(&mut self) -> Option<&mut T> { self.items.last_mut() } fn top(&mut self) -> &mut T { let n = self.items.len(); &mut self.items[n - 1] } }
#[derive(Clone, Debug)] struct Pt { x: i32 }
fn largest<T: PartialOrd>(v: &mut [T]) -> &mut T { let mut i = 0; for j in 1..v.len() { if v[j] > v[i] { i = j; } } &mut v[i] }
fn main() {
    run(&mut A { v: vec![] }); let mut m = M { m: BTreeMap::new(), hits: 0 }; run(&mut m); println!("{} {:?}", m.hits, m.m);
    let mut s = Stack { items: vec![1, 2, 3] }; if let Some(t) = s.peek_mut() { *t = 10; } *s.top() += 1; println!("{:?}", s.items); s.peek_mut().map(|t| *t *= 2); println!("{:?}", s.items);
    let mut p = Stack { items: vec![Pt { x: 1 }] }; p.top().x = 5; if let Some(t) = p.peek_mut() { t.x += 1; } *p.top() = Pt { x: p.items[0].x * 2 }; println!("{:?}", p.items);
    let mut v = vec![3, 8, 4]; *largest(&mut v) = 0; println!("{v:?}"); let mut w = vec!["b".to_string(), "a".to_string()]; largest(&mut w).push('!'); println!("{w:?}");
}
