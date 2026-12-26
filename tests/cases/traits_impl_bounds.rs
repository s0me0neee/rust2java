trait Shape {
    fn area(&self) -> f64;
    fn name(&self) -> String { "shape".to_string() }
}
#[derive(Clone, Debug)]
struct Sq(f64);
impl Shape for Sq {
    fn area(&self) -> f64 { self.0 * self.0 }
}
#[derive(Debug, Default)]
struct Group<T> { items: Vec<T> }
impl<T> Group<T> {
    fn new() -> Self { Group { items: Vec::new() } }
    fn push(&mut self, t: T) { self.items.push(t); }
    fn len(&self) -> usize { self.items.len() }
}
impl<S: Shape> Group<S> {
    fn total(&self) -> f64 { self.items.iter().map(|s| s.area()).sum() }
    fn biggest(&self) -> Option<&S> {
        self.items.iter().max_by(|a, b| a.area().total_cmp(&b.area()))
    }
}
struct Boxed<T> { inner: T, scale: f64 }
impl<T> Shape for Boxed<T> where T: Shape {
    fn area(&self) -> f64 { self.inner.area() * self.scale }
    fn name(&self) -> String { format!("boxed {}", self.inner.name()) }
}
trait Store<K> { fn get(&self, k: &K) -> Option<K>; fn all(&self) -> Vec<K>; }
struct Mem { v: Vec<String> }
impl Store<String> for Mem {
    fn get(&self, k: &String) -> Option<String> { self.v.iter().find(|x| *x == k).cloned() }
    fn all(&self) -> Vec<String> { self.v.clone() }
}
struct Front<K, St> { store: St, log: Vec<K> }
impl<K: Clone, St: Store<K>> Front<K, St> {
    fn look(&mut self, k: K) -> bool {
        let hit = self.store.get(&k).map(|x| { self.log.push(x); 1 }).unwrap_or(0);
        hit == 1
    }
}
fn count<S: Store<String>>(s: &S) -> usize { s.all().iter().map(|x| x.len()).sum() }
fn main() {
    let mut g = Group::new();
    g.push(Sq(2.0));
    g.push(Sq(3.0));
    println!("{} {:?} {}", g.total(), g.biggest(), g.len());
    let b = Boxed { inner: Sq(1.5), scale: 2.0 };
    println!("{} {}", b.area(), b.name());
    let m = Mem { v: vec!["a".into(), "bcd".into()] };
    println!("{}", count(&m));
    let mut f = Front { store: m, log: vec![] };
    println!("{} {} {:?}", f.look("a".into()), f.look("q".into()), f.log);
}
