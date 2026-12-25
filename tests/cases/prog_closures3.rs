use std::collections::HashMap;
fn compose<A, B, C>(f: impl Fn(A) -> B, g: impl Fn(B) -> C) -> impl Fn(A) -> C {
    move |x| g(f(x))
}
struct Memo<F: Fn(u64) -> u64> {
    f: F,
    c: HashMap<u64, u64>,
    hits: u32,
}
impl<F: Fn(u64) -> u64> Memo<F> {
    fn new(f: F) -> Self {
        Memo {
            f,
            c: HashMap::new(),
            hits: 0,
        }
    }
    fn get(&mut self, k: u64) -> u64 {
        if let Some(&v) = self.c.get(&k) {
            self.hits += 1;
            return v;
        }
        let v = (self.f)(k);
        self.c.insert(k, v);
        v
    }
}
fn counter() -> impl FnMut() -> u32 {
    let mut c = 0;
    move || {
        c += 1;
        c
    }
}
fn main() {
    println!("{}", compose(|x: i32| x + 1, |y: i32| format!("<{y}>"))(4));
    let mut m = Memo::new(|x| x * x);
    let a = m.get(4);
    println!("{} {} {}", a, m.get(4), m.hits);
    let mut c = counter();
    c();
    println!("{}", c());
}
