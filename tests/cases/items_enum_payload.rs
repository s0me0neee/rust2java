#[derive(Debug, Clone)]
enum Shape { Circle(f64), Rect { w: f64, h: f64 }, Named(String, Box<Shape>), Pt((i32, i32)), Count(u32) }
impl Shape {
    fn grow(&mut self, k: f64) { match self { Shape::Circle(r) => *r *= k, Shape::Rect { w, h } => { *w *= k; *h += 1.0; } Shape::Named(n, inner) => { n.push('+'); inner.grow(k); } Shape::Pt(p) => p.0 += 1, Shape::Count(c) => bump(c) } }
}
fn bump(n: &mut u32) { *n += 1; }
struct Acc { shape: Shape, all: Vec<Shape> }
fn main() {
    let mut s = Shape::Circle(1.5); s.grow(2.0); println!("{s:?}");
    let mut r = Shape::Rect { w: 1.0, h: 2.0 }; r.grow(3.0); println!("{r:?}");
    let mut n = Shape::Named("n".into(), Box::new(Shape::Count(1))); n.grow(1.0); n.grow(1.0); println!("{n:?}");
    let mut a = Acc { shape: Shape::Pt((1, 1)), all: vec![s.clone(), r.clone()] }; a.shape.grow(1.0); for x in &mut a.all { x.grow(2.0); } println!("{:?} {:?}", a.shape, a.all);
    if let Shape::Circle(r) = &mut s { *r = 9.0; } println!("{s:?}");
    if let Shape::Named(name, _) = &mut n { name.clear(); } println!("{n:?}");
    for x in a.all.iter_mut() { if let Shape::Rect { w, .. } = x { *w = 0.0; } } println!("{:?}", a.all);
}
