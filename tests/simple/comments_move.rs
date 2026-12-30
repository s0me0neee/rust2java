//! Types first, impls after.

/// A pair.
struct Pair {
    /// Left.
    a: i32,
    b: i32, // right
}

/// A shape.
#[derive(Debug)]
enum Shape {
    /// No sides.
    Dot,
    /// One side.
    Line(i32), // its length
    /* a block
    of two lines */
    Box {
        w: i32,
    },
}

/// Doubles.
fn twice(x: i32) -> i32 {
    // Not with a shift.
    let y = x + x; // sum

    // Given back.
    if y > 100 {
        // Too much.
        return 100;
    }
    y
}

// The limit.
const LIMIT: i32 = 5;

/// Things with a size.
trait Sized2 {
    /// The size.
    fn size(&self) -> i32;
}

impl Pair {
    /// Both.
    fn sum(&self) -> i32 {
        // Easy.
        self.a + self.b
    }
}

impl Sized2 for Shape {
    fn size(&self) -> i32 {
        // By kind.
        match self {
            Shape::Dot => 0,
            Shape::Line(n) => *n,
            Shape::Box { w } => *w,
        }
    }
}

/// The start.
fn main() {
    let p = Pair { a: 1, b: 2 };
    println!("{} {} {}", p.sum(), twice(60), LIMIT);
    for s in [Shape::Dot, Shape::Line(3), Shape::Box { w: 4 }] {
        println!("{:?} {}", s, s.size()); // each
    }
}
