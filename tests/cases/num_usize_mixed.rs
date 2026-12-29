fn a() {
    let mut xs = [1usize, 2, 3];
    xs[1] = 70_000 * 70_000;
    println!("{}", xs[1]);
}
fn b() {
    let mut xs = [1usize, 2, 3];
    xs[1] = 70_000 * 70_000;
    let i = xs[0];
    println!("{}", xs[i]);
}
fn c() {
    let mut xs = vec![1usize, 2, 3];
    let k = 3_000_000_000;
    xs[1] = k;
    let i = xs[0];
    println!("{} {}", xs[i], xs[i] % 7);
}
fn d(n: u64, v: &[i32]) -> bool {
    let i = (n % 5) as usize;
    let big = n as usize;
    (n as usize) < v.len() && v[i] > 0 && big > 3
}
fn e(m: usize, v: &[usize]) -> usize {
    let mut t = 0;
    for i in 0..v.len() {
        t = (t * 31 + v[i]) % m;
    }
    t
}
fn f(s: &str) -> Option<usize> {
    let n: usize = s.parse().ok()?;
    if n > 10 { None } else { Some(n) }
}
fn g(n: u64) -> (u64, u64, bool, u64) {
    (n / 2, n % 8, n % 2 == 0, n % 10)
}
fn main() {
    a();
    b();
    c();
    println!(
        "{} {} {:?} {:?}",
        d(7, &[1; 5]),
        e(1000, &[1, 2]),
        f("5"),
        g(9)
    );
    let r: Result<usize, _> = usize::try_from(5u64);
    println!("{r:?}");
}
