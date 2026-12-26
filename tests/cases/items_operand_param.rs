use std::ops::{Add, Mul};
#[derive(Debug, Clone, PartialEq)]
struct Tagged<T> { tag: T, n: i32 }
impl<T, U> Add<Tagged<U>> for Tagged<T> {
    type Output = Tagged<T>;
    fn add(self, o: Tagged<U>) -> Tagged<T> { Tagged { tag: self.tag, n: self.n + o.n } }
}
impl<T> Mul<i32> for Tagged<T> {
    type Output = Tagged<T>;
    fn mul(self, k: i32) -> Tagged<T> { Tagged { tag: self.tag, n: self.n * k } }
}
fn main() {
    let a = Tagged { tag: "a", n: 1 };
    let b = Tagged { tag: 'b', n: 20 };
    println!("{:?}", a.clone() + b.clone());
    println!("{:?} {:?}", b + a.clone(), a * 3);
}
