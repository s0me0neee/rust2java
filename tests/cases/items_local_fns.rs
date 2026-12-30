fn a() -> i32 {
    fn go(x: i32) -> i32 {
        x + 1
    }
    go(1)
}
fn b() -> i32 {
    fn go(x: i32) -> i32 {
        x * 10
    }
    go(2)
}
fn main() {
    println!("{} {}", a(), b());
}
