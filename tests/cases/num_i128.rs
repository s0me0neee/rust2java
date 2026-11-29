// i128 / u128 as java.math.BigInteger: literals, arithmetic, wrapping, casts, parsing, methods.
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Default)]
struct Account {
    id: u32,
    cents: i128,
}

fn fib(n: u32) -> u128 {
    let (mut a, mut b) = (0u128, 1u128);
    for _ in 0..n {
        let t = a + b;
        a = b;
        b = t;
    }
    a
}

fn factorial(n: u32) -> u128 {
    let mut acc: u128 = 1;
    for i in 1..=n {
        acc *= i as u128;
    }
    acc
}

fn gcd(a: u128, b: u128) -> u128 {
    if b == 0 { a } else { gcd(b, a % b) }
}

fn main() {
    let big: i128 = 170141183460469231731687303715884105727;
    let neg = -12345678901234567890123456789i128;
    let mixed = big / 7 + neg * 3 - 1;
    println!("{} {} {}", big, neg, mixed);
    println!("fib(150) = {} 30! = {}", fib(150), factorial(30));
    println!("gcd {}", gcd(factorial(20), fib(90)));

    let mut acc: u128 = factorial(25);
    acc += 5;
    acc -= 1;
    acc %= 1_000_000_007;
    acc <<= 3;
    println!("{} {:x} {:>12}|{:<6}|", acc, acc, acc, 7u128);

    let parsed: i128 = "-99999999999999999999999".parse().unwrap();
    let bad = "1e5".parse::<u128>();
    let too_big = "340282366920938463463374607431768211456".parse::<u128>();
    println!("{} {} {:?} {}", parsed, bad.is_err(), too_big.is_ok(), parsed < 0);

    let top = big.max(neg).min(mixed);
    println!("{} {} {} {}", top, neg.abs(), (-5i128).signum(), 3i128.pow(70));
    println!("{:?} {:?}", big.checked_mul(2), 10i128.checked_mul(10));
    println!("{} {}", u128::MAX.wrapping_add(2), 0u128.saturating_sub(5));
    println!("{} {}", i128::MIN, u128::MAX);

    // Plain arithmetic wraps like rustc -O.
    let mut w = u128::MAX;
    w += 1;
    let mut m = i128::MAX;
    m = m * 2;
    println!("wrapped {} {}", w, m);

    let mut v: Vec<u128> = vec![30, 10, 20, fib(100)];
    v.sort();
    let total: u128 = v.iter().sum();
    println!("{:?} sum={} max={:?}", v, total, v.iter().max());

    let small = (mixed % 1000) as i64;
    let back = small as i128 * 2;
    let x = u64::MAX;
    let y = x as u128 * 2;
    let as_float = (fib(100) as f64) / 1e20;
    println!("{} {} {} {:.4} {}", small, back, y, as_float, (y >> 60) as u32);

    let bits = (1u128 << 100) | 0xff;
    println!("{} {} {} {}", bits, bits & 0xf0, bits ^ 1, bits.count_ones());

    let mut ledger: HashMap<u128, i128> = HashMap::new();
    *ledger.entry(fib(120)).or_insert(0) += big;
    *ledger.entry(fib(120)).or_insert(0) -= 1;
    println!("{:?}", ledger.get(&fib(120)));

    let a = Account { id: 1, cents: neg };
    let b = Account { cents: a.cents + 1, ..a.clone() };
    println!("{:?} {} {:?}", b, a == b, Account::default());
    println!("{}", if a.cents == neg && b.cents != neg { "ok" } else { "bad" });
}
