#[derive(Clone, Debug)] struct P { x: i32 }
struct Slot<T> { v: Option<T>, d: T, l: Vec<T> }
impl<T: Clone> Slot<T> {
    fn put(&mut self, x: T) -> T { let old = std::mem::replace(&mut self.d, x); if let Some(v) = &mut self.v { *v = old.clone(); } old }
    fn all(&mut self, x: &T) { for e in &mut self.l { *e = x.clone(); } if let Some(v) = self.v.as_mut() { *v = x.clone(); } let r = &mut self.d; *r = x.clone(); }
}
fn main() { let mut s = Slot { v: Some(1), d: 2, l: vec![3, 4] }; println!("{}", s.put(9)); println!("{:?} {} {:?}", s.v, s.d, s.l); s.all(&6); println!("{:?} {} {:?}", s.v, s.d, s.l);
  let mut s = Slot { v: Some(P { x: 1 }), d: P { x: 2 }, l: vec![P { x: 3 }] }; println!("{:?}", s.put(P { x: 9 })); println!("{:?} {:?} {:?}", s.v, s.d, s.l); s.all(&P { x: 6 }); println!("{:?} {:?} {:?}", s.v, s.d, s.l); }
