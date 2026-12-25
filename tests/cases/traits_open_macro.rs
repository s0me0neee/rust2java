trait Bits {
    fn low(&self) -> bool;
}
macro_rules! imp { ($($t:ty),*) => { $(impl Bits for $t { fn low(&self) -> bool { *self % 2 == 1 } })* } }
imp!(i32, i64, usize);
impl<T: Bits> Bits for &T {
    fn low(&self) -> bool {
        (**self).low()
    }
}
impl<T: Bits + ?Sized> Bits for Box<T> {
    fn low(&self) -> bool {
        (**self).low()
    }
}
fn count<T: Bits>(xs: &[T]) -> usize {
    xs.iter().filter(|x| x.low()).count()
}
trait Loud {
    fn loud(&self) -> String;
}
impl<T: std::fmt::Display> Loud for T {
    fn loud(&self) -> String {
        format!("{self}!").to_uppercase()
    }
}
fn shout<T: Loud>(x: T) -> String {
    x.loud()
}
fn main() {
    println!(
        "{} {} {}",
        count(&[1, 2, 3]),
        count(&[1i64, 5]),
        count(&[2usize])
    );
    let b: Vec<Box<dyn Bits>> = vec![Box::new(3), Box::new(4i64)];
    println!("{}", b.iter().filter(|x| x.low()).count());
    println!("{} {} {}", shout("hi"), 5.loud(), shout(2.5));
}
