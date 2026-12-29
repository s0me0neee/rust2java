trait Conv<T> {
    fn conv(&self, t: T) -> T;
}
struct Times(usize);
impl Conv<i32> for Times {
    fn conv(&self, t: i32) -> i32 {
        t * self.0 as i32
    }
}
impl Conv<String> for Times {
    fn conv(&self, t: String) -> String {
        t.repeat(self.0)
    }
}
impl Conv<f64> for Times {
    fn conv(&self, t: f64) -> f64 {
        t / self.0 as f64
    }
}
trait Visit<N> {
    fn visit(&mut self, n: &N);
    fn both(&mut self, a: &N, b: &N) {
        self.visit(a);
        self.visit(b);
    }
}
struct Leaf(i32);
struct Branch(Vec<Leaf>);
#[derive(Default)]
struct Sum {
    t: i32,
    branches: i32,
}
impl Visit<Leaf> for Sum {
    fn visit(&mut self, n: &Leaf) {
        self.t += n.0;
    }
}
impl Visit<Branch> for Sum {
    fn visit(&mut self, n: &Branch) {
        self.branches += 1;
        for l in &n.0 {
            self.visit(l);
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq)]
enum Shape {
    Dot,
    Sq(i32),
}
trait Hits<O> {
    fn hits(&self, o: &O) -> bool;
}
impl Hits<Shape> for Shape {
    fn hits(&self, o: &Shape) -> bool {
        self == o
    }
}
impl Hits<i32> for Shape {
    fn hits(&self, o: &i32) -> bool {
        matches!(self, Shape::Sq(n) if n == o)
    }
}
fn main() {
    let t = Times(3);
    println!(
        "{} {} {}",
        t.conv(5),
        Times(2).conv("ab".to_string()),
        t.conv(1.5)
    );
    let mut s = Sum::default();
    s.visit(&Leaf(2));
    s.visit(&Branch(vec![Leaf(3), Leaf(4)]));
    println!("{} {}", s.t, s.branches);
    println!(
        "{} {} {}",
        Shape::Dot.hits(&Shape::Dot),
        Shape::Sq(2).hits(&2),
        Shape::Sq(2).hits(&Shape::Sq(3))
    );
}
