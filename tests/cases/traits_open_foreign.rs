trait Shape {
    fn area(&self) -> f64;
}
impl Shape for f64 {
    fn area(&self) -> f64 {
        self * self
    }
}
struct Sq(f64);
impl Shape for Sq {
    fn area(&self) -> f64 {
        self.0 * self.0
    }
}
fn show<T: Shape>(t: &T) -> f64 {
    t.area()
}
fn main() {
    println!("{:.1} {:.1}", show(&2.0), show(&Sq(3.0)));
}
