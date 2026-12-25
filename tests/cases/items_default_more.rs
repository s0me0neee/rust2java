use std::collections::HashMap;
#[derive(Debug, Default, Clone, PartialEq)]
enum Mode {
    #[default]
    Idle,
    Busy(u32),
}
#[derive(Debug, Default, Clone)]
struct Cfg {
    mode: Mode,
    tags: Vec<String>,
    ratio: f64,
}
#[derive(Debug)]
struct Reg<T> {
    m: HashMap<u32, T>,
}
impl<T: Default + Clone> Reg<T> {
    fn get(&mut self, k: u32) -> &mut T {
        self.m.entry(k).or_default()
    }
    fn or_def(&self, k: u32) -> T {
        self.m.get(&k).cloned().unwrap_or_default()
    }
}
fn make<T: Default>() -> T {
    T::default()
}
fn pair<A: Default, B: Default>() -> (A, B) {
    (A::default(), B::default())
}
fn main() {
    let c: Cfg = make();
    println!("{:?}", c);
    let v: Vec<i32> = make();
    println!("{:?}", v);
    let o: Option<u8> = make();
    println!("{:?}", o);
    let p: (Mode, String) = pair();
    println!("{:?}", p);
    let mut r: Reg<Cfg> = Reg { m: HashMap::new() };
    r.get(1).tags.push("x".into());
    r.get(1).mode = Mode::Busy(3);
    println!("{:?} {:?}", r.or_def(1), r.or_def(2));
    let mut s: Reg<Vec<i32>> = Reg { m: HashMap::new() };
    s.get(7).push(5);
    println!("{:?}", s.or_def(7));
}
