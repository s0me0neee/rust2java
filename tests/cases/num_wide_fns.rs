fn fact(n: usize) -> usize {
    if n <= 1 { 1 } else { n * fact(n - 1) }
}
fn tri(n: usize) -> usize {
    n * (n + 1) / 2
}
fn gcd(a: usize, b: usize) -> usize {
    if b == 0 { a } else { gcd(b, a % b) }
}
fn lcm(a: usize, b: usize) -> usize {
    a / gcd(a, b) * b
}
fn pow_mod(mut b: usize, mut e: usize, m: usize) -> usize {
    let mut r = 1;
    b %= m;
    while e > 0 {
        if e & 1 == 1 {
            r = r * b % m;
        }
        b = b * b % m;
        e >>= 1;
    }
    r
}
fn is_prime(n: usize) -> bool {
    if n < 2 {
        return false;
    }
    let mut i = 2;
    while i * i <= n {
        if n % i == 0 {
            return false;
        }
        i += 1;
    }
    true
}
fn describe(total: usize, parts: usize) -> String {
    format!("{total}/{parts}={}", total / parts)
}
fn sum_to(xs: &[usize], limit: usize) -> usize {
    let mut s = 0;
    for &x in xs {
        if x > limit {
            continue;
        }
        s += x;
    }
    s
}
fn main() {
    println!("{} {}", fact(15), tri(100_000));
    println!("{} {}", lcm(1_000_003, 999_983), gcd(fact(13), 1 << 40));
    println!(
        "{} {}",
        pow_mod(123_456_789, 1_000_000, 1_000_000_007),
        is_prime(2_147_483_647)
    );
    println!("{}", describe(tri(200_000), 7));
    println!(
        "{}",
        sum_to(&[2_000_000_000, 1_500_000_000, 9], 2_100_000_000)
    );
}
