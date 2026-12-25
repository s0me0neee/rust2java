trait Unit {
    const NAME: &'static str;
    fn scale() -> f64;
}
struct Feet;
struct Mile;
impl Unit for Feet {
    const NAME: &'static str = "ft";
    fn scale() -> f64 {
        0.3048
    }
}
impl Unit for Mile {
    const NAME: &'static str = "mi";
    fn scale() -> f64 {
        1609.344
    }
}
fn desc<U: Unit>(v: f64) -> String {
    format!("{}{}={:.2}", v, U::NAME, v * U::scale())
}
fn main() {
    println!("{} {}", desc::<Feet>(10.0), desc::<Mile>(2.0));
}
