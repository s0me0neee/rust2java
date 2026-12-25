use std::collections::HashMap;
use std::hash::Hash;
struct Memo<F> {
    f: F,
    calls: u32,
}
impl<F: Fn(i32) -> i32> Memo<F> {
    fn new(f: F) -> Self {
        Memo { f, calls: 0 }
    }
    fn get(&mut self, x: i32) -> i32 {
        self.calls += 1;
        (self.f)(x)
    }
}
struct Cache<K, V, F> {
    f: F,
    map: HashMap<K, V>,
}
impl<K: Hash + Eq + Clone, V: Clone, F> Cache<K, V, F>
where
    F: Fn(&K) -> V,
{
    fn new(f: F) -> Self {
        Cache {
            f,
            map: HashMap::new(),
        }
    }
    fn get(&mut self, k: K) -> V {
        if let Some(v) = self.map.get(&k) {
            return v.clone();
        }
        let v = (self.f)(&k);
        self.map.insert(k.clone(), v.clone());
        v
    }
}
struct Counter<G> {
    step: G,
    n: i32,
}
impl<G> Counter<G>
where
    G: FnMut(i32) -> i32,
{
    fn tick(&mut self) -> i32 {
        self.n = (self.step)(self.n);
        self.n
    }
}
struct Both<A, B> {
    a: A,
    b: B,
}
impl<X, Y> Both<X, Y> {
    fn swap(self) -> Both<Y, X> {
        Both {
            a: self.b,
            b: self.a,
        }
    }
}
impl<X: std::fmt::Display, Y> Both<X, Y> {
    fn show(&self) -> String {
        format!("<{}>", self.a)
    }
}
struct Btn<F: Fn(&str)> {
    cb: F,
}
impl<F: Fn(&str)> Btn<F> {
    fn click(&self) {
        (self.cb)("clicked");
    }
}
fn apply<F: Fn(i32) -> i32>(m: &mut Memo<F>, x: i32) -> i32 {
    m.get(x) + m.get(x + 1)
}
fn main() {
    let mut m = Memo::new(|x| x * x);
    println!("{} {} {}", m.get(3), m.get(4), m.calls);
    println!("{}", apply(&mut m, 1));
    let mut c = Cache::new(|s: &String| s.len());
    println!("{} {}", c.get("abc".to_string()), c.get("abc".to_string()));
    let mut t = Counter {
        step: |x| x + 2,
        n: 1,
    };
    t.tick();
    println!("{}", t.tick());
    let b = Both { a: 1, b: "z" }.swap();
    println!("{} {}", b.show(), b.b);
    Btn {
        cb: |s| println!("{s}"),
    }
    .click();
}
