trait Bump { fn bump(&mut self); fn bumped(&mut self) -> i32; }
impl Bump for i32 { fn bump(&mut self) { *self += 1; } fn bumped(&mut self) -> i32 { *self += 10; *self } }
trait Shout { fn shout(&mut self); }
impl Shout for String { fn shout(&mut self) { self.push('!'); *self = self.to_uppercase(); } }
trait Grow { fn grow(&mut self, n: usize); }
impl Grow for Vec<i32> { fn grow(&mut self, n: usize) { for i in 0..n { self.push(i as i32); } } }
struct S { n: i32 }
fn main() {
    let mut x = 1; x.bump(); x.bump(); println!("{x}");
    let y = x.bumped(); println!("{x} {y}");
    let mut s = String::from("hi"); s.shout(); println!("{s}");
    let mut v = vec![7]; v.grow(2); println!("{v:?}"); v[0].bump(); println!("{v:?}");
    let mut st = S { n: 5 }; st.n.bump(); println!("{}", st.n);
}
