use std::ops::BitAnd;
fn f<T: BitAnd<Output = T>>(a: T, b: T) -> T {
    a & b
}
fn main() {
    println!("{}", f(6, 3));
}
