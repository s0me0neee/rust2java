use std::fmt;
#[derive(Debug, Clone)]
enum Shape { Circle { radius: f64 }, Rect { w: f64, h: f64 } }
impl Shape {
    fn radius(&self) -> f64 { match self { Shape::Circle { radius } => radius * 2.0, Shape::Rect { w, h } => w.max(*h) / 2.0 } }
    fn w(&self) -> Option<f64> { match self { Shape::Rect { w, .. } => Some(*w), _ => None } }
}
#[derive(Debug)]
enum E { Io { source: std::num::ParseIntError, line: usize }, Other(String) }
impl fmt::Display for E {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self { E::Io { source, line } => write!(f, "{line}: {source}"), E::Other(s) => write!(f, "{s}") }
    }
}
impl std::error::Error for E {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self { E::Io { source, .. } => Some(source), _ => None }
    }
}
fn main() {
    let c = Shape::Circle { radius: 1.5 };
    let r = Shape::Rect { w: 2.0, h: 6.0 };
    println!("{} {} {:?} {:?}", c.radius(), r.radius(), c.w(), r.w());
    if let Shape::Circle { radius } = &c { println!("{radius}"); }
    let e = E::Io { source: "x".parse::<i32>().unwrap_err(), line: 3 };
    use std::error::Error;
    println!("{e} {}", e.source().is_some());
    println!("{} {}", E::Other("o".into()), E::Other("o".into()).source().is_some());
}
