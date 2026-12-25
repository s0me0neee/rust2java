#[derive(Debug, Clone, Default)]
struct Item {
    name: String,
    price: f64,
}
#[derive(Debug, Clone, Default, PartialEq)]
struct P {
    x: i32,
    y: i32,
}
fn first_or<T: Default + Clone>(v: &[T]) -> T {
    v.first().cloned().unwrap_or_default()
}
fn main() {
    let a: Item = first_or(&[]);
    println!("{} {}", a.name.len(), a.price);
    let p = P::default();
    println!("{} {}", p.x, p == P { x: 0, y: 0 });
}
