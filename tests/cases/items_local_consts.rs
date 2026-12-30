const N: i32 = 1;
fn a() -> i32 {
    const N: i32 = 5;
    const LIST: [i32; 2] = [1, 2];
    N + LIST[0]
}
fn b() -> u64 {
    const N: u64 = 7;
    const LIST: [u64; 2] = [3, 4];
    let f = |x: u64| x * N;
    f(2) + LIST[1]
}
fn c() -> i32 {
    static N: i32 = 9;
    {
        const N: i32 = 11;
        print!("{} ", N);
    }
    N
}
struct S;
impl S {
    fn d(&self) -> usize {
        const N: usize = 3;
        [0; N].len()
    }
    fn e(&self) -> &'static str {
        const N: &str = "x";
        N
    }
}
fn main() {
    println!("{} {} {} {} {} {}", N, a(), b(), c(), S.d(), S.e());
}
