#[derive(Debug, Clone, PartialEq)]
struct P { x: f64, name: String, tags: Vec<String> }
impl P {
    fn x(&self) -> f64 { self.x * 2.0 }
    fn name(&self) -> &str { &self.name }
    fn tags(&self) -> impl Iterator<Item = &String> { self.tags.iter() }
}
#[derive(Debug, Clone, Copy, PartialEq)]
struct Q { w: i32, h: i32 }
impl Q { fn w(&self) -> i32 { self.w } fn h(self) -> i32 { self.h } }
fn main() {
    let p = P { x: 1.5, name: "a".into(), tags: vec!["t".into(), "u".into()] };
    println!("{} {} {} {}", p.x, p.x(), p.name(), p.tags().count());
    let P { x, name, .. } = &p;
    println!("{x} {name}");
    let q = Q { w: 2, h: 3 };
    println!("{} {} {}", q.w(), q.h(), q.w);
}
