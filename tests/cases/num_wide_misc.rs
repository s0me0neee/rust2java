const BIG: usize = 10_000_000_000;
const MOD: usize = 1_000_000_007;
static SCALE: usize = 1 << 33;
trait Score {
    fn score(&self) -> usize;
    fn twice(&self) -> usize {
        self.score() * 2
    }
}
struct A(usize);
struct B {
    xs: Vec<usize>,
}
impl Score for A {
    fn score(&self) -> usize {
        self.0 * self.0
    }
}
impl Score for B {
    fn score(&self) -> usize {
        self.xs.len()
    }
}
fn bump(total: &mut usize, by: usize) {
    *total += by * by;
}
fn split(n: usize) -> (usize, usize) {
    (n * n, n % 10)
}
fn find(limit: usize) -> Option<usize> {
    (1..).map(|i| i * i * i).find(|&x| x > limit)
}
fn checked(a: usize, b: usize) -> Result<usize, String> {
    a.checked_mul(b).ok_or_else(|| "overflow".to_string())
}
fn main() {
    println!("{BIG} {} {}", BIG / 3, SCALE + MOD);
    let items: Vec<Box<dyn Score>> = vec![Box::new(A(77_777)), Box::new(B { xs: vec![1, 2] })];
    println!("{}", items.iter().map(|s| s.twice()).sum::<usize>());
    let mut t = 0;
    bump(&mut t, 60_000);
    bump(&mut t, 5);
    println!("{t}");
    let (sq, last) = split(99_999);
    println!("{sq} {last}");
    println!(
        "{:?} {:?} {:?}",
        find(5_000_000_000),
        checked(100_000, 100_000),
        checked(usize::MAX, 2)
    );
    println!(
        "{} {}",
        3usize.pow(25),
        100_000usize.saturating_mul(100_000).abs_diff(1)
    );
    println!("{} {}", (BIG as u64) + 1, (1u64 << 35) as usize + 1);
    println!("{}", isize::pow(-3, 21));
}
