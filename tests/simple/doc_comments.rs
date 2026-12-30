//! A file comment.
//! With `C:\users` and \u{1F600}, which Java would read as escapes.

/// Adds one.
///
/// # Examples
/// `inc(1)` is 2; */ ends nothing here.
#[inline]
fn inc(x: i32) -> i32 {
    //! Inside the function.
    x + 1 // plain, C:\\users
}

/** A block doc
 * of two lines. */
#[derive(Debug, Clone)]
struct Point {
    /// The x.
    x: i32,
    y: i32, // The y.
}

#[derive(Debug)]
/// After the attribute.
struct Unit;

impl Point {
    /// The sum.
    fn sum(&self) -> i32 {
        self.x + self.y
    }
}

/// A kind.
#[derive(Debug)]
enum Kind {
    /// The first.
    A,
    /// The second.
    B(i32),
}

/* outer /* inner */ still a comment */
/// The start.
fn main() {
    let p = Point { x: 1, y: 2 };
    println!("{} {:?}", inc(p.sum()), p.clone());
    println!("{:?} {:?} {:?}", Kind::A, Kind::B(2), Unit);
}
