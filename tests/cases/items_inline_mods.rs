mod shapes {
    #[derive(Debug, Clone)]
    pub struct Circle {
        pub r: f64,
    }
    pub enum Any {
        C(Circle),
        Unit,
    }
    impl Circle {
        pub fn new(r: f64) -> Self {
            Circle { r }
        }
    }
}
mod render {
    use super::shapes::{Any, Circle};
    use std::fmt;
    pub trait Draw {
        fn draw(&self) -> String;
        fn twice(&self) -> String {
            format!("{0}{0}", self.draw())
        }
    }
    impl Draw for Circle {
        fn draw(&self) -> String {
            format!("({})", scale(self.r))
        }
    }
    impl Draw for Any {
        fn draw(&self) -> String {
            match self {
                Any::C(c) => c.draw(),
                Any::Unit => "u".to_string(),
            }
        }
    }
    impl fmt::Display for Circle {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "circle {}", self.r)
        }
    }
    fn scale(x: f64) -> f64 {
        x * 10.0
    }
}
use render::Draw;
use shapes::*;
impl Circle {
    fn area2(&self) -> f64 {
        3.0 * self.r * self.r
    }
}
impl From<f64> for Circle {
    fn from(r: f64) -> Self {
        Circle::new(r)
    }
}
fn main() {
    let c = Circle::new(1.5);
    println!("{} {} {:?} {}", c.draw(), c, c, c.area2());
    println!("{} {}", Any::C(c).twice(), Any::Unit.draw());
    let d: Circle = 2.5.into();
    println!("{}", d);
}
