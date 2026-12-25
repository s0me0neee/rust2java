#[derive(Clone, Debug)]
struct P {
    x: i32,
    tags: Vec<String>,
}
fn twice<T: Clone>(x: &T) -> (T, T) {
    (x.clone(), x.clone())
}
fn fill<T: Clone>(x: T, n: usize) -> Vec<T> {
    vec![x; n]
}
fn dup<T: Clone>(v: &[T]) -> Vec<T> {
    let mut o = v.to_vec();
    o.extend_from_slice(v);
    o
}
struct Hist<T> {
    all: Vec<T>,
    cur: T,
}
impl<T: Clone> Hist<T> {
    fn new(cur: T) -> Self {
        Hist { all: vec![], cur }
    }
    fn save(&mut self) {
        self.all.push(self.cur.clone());
    }
    fn undo(&mut self) {
        if let Some(p) = self.all.pop() {
            self.cur = p;
        }
    }
}
fn main() {
    let p = P {
        x: 1,
        tags: vec!["a".into()],
    };
    let (mut a, b) = twice(&p);
    a.x = 9;
    a.tags.push("b".into());
    println!("{a:?} {b:?} {p:?}");
    let mut v = fill(p.clone(), 2);
    v[0].x = 5;
    println!("{v:?}");
    let mut d = dup(&v);
    d[0].x = 77;
    println!("{} {} {}", d[0].x, d[2].x, v[0].x);
    let mut h = Hist::new(p);
    h.save();
    h.cur.x = 42;
    h.cur.tags.clear();
    h.undo();
    println!("{:?}", h.cur);
    let mut g = fill(vec![0; 2], 2);
    g[0][1] = 7;
    println!("{g:?}");
    let mut hv = Hist::new(vec![1, 2]);
    hv.save();
    hv.cur.push(3);
    println!("{:?}", hv.cur);
    hv.undo();
    println!("{:?}", hv.cur);
}
