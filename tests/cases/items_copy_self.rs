#[derive(Debug, Clone, Copy, PartialEq)]
struct P { x: i32, y: i32 }
impl P {
    fn moved(mut self, d: i32) -> P { self.x += d; self }
    fn sum_after(mut self) -> i32 { self.bump(); self.x + self.y }
    fn bump(&mut self) { self.y += 10; }
    fn plain(self) -> i32 { self.x }
    fn through(mut self) -> P { let r = &mut self; r.x = 99; *r }
}
#[derive(Debug, Clone)]
struct B { v: Vec<i32> }
impl B { fn with(mut self, n: i32) -> B { self.v.push(n); self } }
fn free(mut p: P) -> i32 { p.x = 7; p.x }
fn main() {
    let p = P { x: 1, y: 2 };
    let q = p.moved(5).moved(1);
    println!("{p:?} {q:?}");
    println!("{} {p:?}", p.sum_after());
    println!("{} {p:?} {:?} {p:?}", free(p), p.through());
    let ps = vec![p; 2];
    let r = ps[0].moved(3);
    println!("{ps:?} {r:?} {}", p.plain());
    println!("{:?}", ps.iter().map(|p| p.moved(1)).collect::<Vec<_>>());
    println!("{ps:?}");
    let b = B { v: vec![1] }.with(2).with(3);
    let c = b.clone().with(4);
    println!("{b:?} {c:?}");
}
