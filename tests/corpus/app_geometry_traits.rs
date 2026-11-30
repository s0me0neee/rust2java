use std::fmt;

trait Named {
    fn name(&self) -> String;
}

trait Shape: Named + fmt::Display {
    const SIDES: u32;
    fn area(&self) -> f64;
    fn perimeter(&self) -> f64;
    fn sides(&self) -> u32 {
        Self::SIDES
    }
}

struct Square(f64);
struct Triangle {
    a: f64,
    b: f64,
    c: f64,
}

impl Named for Square {
    fn name(&self) -> String {
        "square".into()
    }
}

impl Named for Triangle {
    fn name(&self) -> String {
        if self.a == self.b && self.b == self.c { "equilateral".into() } else { "triangle".into() }
    }
}

impl fmt::Display for Square {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}({})", self.name(), self.0)
    }
}

impl fmt::Display for Triangle {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}({}, {}, {})", self.name(), self.a, self.b, self.c)
    }
}

impl Shape for Square {
    const SIDES: u32 = 4;
    fn area(&self) -> f64 {
        self.0 * self.0
    }
    fn perimeter(&self) -> f64 {
        4.0 * self.0
    }
}

impl Shape for Triangle {
    const SIDES: u32 = 3;
    fn area(&self) -> f64 {
        let s = self.perimeter() / 2.0;
        (s * (s - self.a) * (s - self.b) * (s - self.c)).sqrt()
    }
    fn perimeter(&self) -> f64 {
        self.a + self.b + self.c
    }
}

fn describe(s: &impl Shape) -> String {
    format!("{} has {} sides, area {:.3}, perimeter {:.1}", s, s.sides(), s.area(), s.perimeter())
}

fn total_area<S: Shape>(shapes: &[S]) -> f64 {
    shapes.iter().map(Shape::area).sum()
}

fn biggest<'a, T: Shape>(a: &'a T, b: &'a T) -> &'a T {
    if a.area() >= b.area() { a } else { b }
}

fn main() {
    let sq = Square(2.5);
    let tri = Triangle { a: 3.0, b: 4.0, c: 5.0 };
    let eq = Triangle { a: 2.0, b: 2.0, c: 2.0 };
    println!("{}", describe(&sq));
    println!("{}", describe(&tri));
    println!("{}", describe(&eq));
    println!("{:.2}", total_area(&[Square(1.0), Square(2.0), Square(3.0)]));
    println!("bigger: {}", biggest(&tri, &eq));
    println!("{} {}", Square::SIDES, <Triangle as Shape>::SIDES);
}
