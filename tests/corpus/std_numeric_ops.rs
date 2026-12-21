fn collatz_len(mut n: u64) -> u32 {
    let mut steps = 0;
    while n != 1 {
        n = if n % 2 == 0 { n / 2 } else { 3 * n + 1 };
        steps += 1;
    }
    steps
}

fn isqrt(n: u64) -> u64 {
    let mut x = (n as f64).sqrt() as u64;
    while x * x > n {
        x -= 1;
    }
    while (x + 1) * (x + 1) <= n {
        x += 1;
    }
    x
}

fn gcd(a: i64, b: i64) -> i64 {
    if b == 0 { a.abs() } else { gcd(b, a % b) }
}

fn main() {
    println!("{:?} {:?}", 200u8.checked_add(55), 200u8.checked_add(56));
    println!("{} {}", 200u8.wrapping_add(100), 250u8.saturating_add(10));
    println!("{} {}", 5u32.saturating_sub(9), 5i32.wrapping_sub(9));
    println!("{:?}", i32::MAX.checked_mul(2));
    println!("{:?}", 10i32.checked_div(0));
    println!("{:?}", 7u32.checked_sub(8));
    println!("{}", i64::MAX.wrapping_add(1) == i64::MIN);
    let (v, o) = 250u8.overflowing_add(10);
    println!("{v} {o}");

    println!("{} {}", (-7i32).rem_euclid(3), -7 % 3);
    println!("{} {}", (-7i32).div_euclid(3), -7 / 3);
    println!("{} {}", 2i64.pow(40), 3u32.pow(4));
    println!("{}", (-5i32).abs() + (-5i32).signum());
    println!("{} {}", 17i32.min(4), 17i32.max(40));
    println!("{}", 15i32.clamp(0, 10));
    println!("{}", (2.5f64).clamp(0.0, 1.0));

    let x: u32 = 0b1011_0000;
    println!("{} {} {}", x.count_ones(), x.leading_zeros(), x.trailing_zeros());
    println!("{}", 1u64 << 40);
    println!("{}", u8::MAX >> 3);
    println!("{}", 0xF0u8 ^ 0xFF);
    println!("{}", !0u16);
    println!("{}", 37u32.is_power_of_two());
    println!("{}", 37u32.next_power_of_two());

    println!("{}", isqrt(1_000_000_007));
    println!("{}", collatz_len(27));
    println!("{}", gcd(-48, 180));
    let lcm = |a: i64, b: i64| a / gcd(a, b) * b;
    println!("{}", (1..=15).fold(1, lcm));

    let f = 7.0f64 / 3.0;
    println!("{:.4} {}", f, f.floor());
    println!("{} {} {}", f.ceil(), f.round(), (-2.5f64).round());
    println!("{}", f.trunc());
    println!("{:.3}", f.fract());
    println!("{}", 2f64.powi(10));
    println!("{:.5}", 2f64.powf(0.5));
    println!("{:.4}", (1.0f64).exp());
    println!("{:.4}", 100f64.ln());
    println!("{}", 1000f64.log10());
    println!("{:.4}", std::f64::consts::PI.sin().abs());
    println!("{}", 3.0f64.hypot(4.0));
    println!("{}", (0.1 + 0.2 == 0.3));
    println!("{}", ((0.1f64 + 0.2) - 0.3).abs() < f64::EPSILON);
    println!("{}", f64::NAN.is_nan());
    println!("{}", (1.0f64 / 0.0).is_infinite());
    println!("{}", 9.99f64 as i32);
    println!("{}", -9.99f64 as i32);
    println!("{}", 300i32 as u8);
    println!("{}", -1i32 as u32);
    println!("{}", 3_000_000_000u32 as i32);
    println!("{}", (65u8 as char).to_ascii_lowercase());
    println!("{}", 1e10f64 as i32);
    let mean = [3.5, 2.0, 8.25].iter().sum::<f64>() / 3.0;
    println!("{mean:.2}");
    let total: u64 = (1..=20u64).product();
    println!("{total}");
    println!("{}", u64::MAX.to_string().len());
    println!("{}", i128::from(i64::MAX) * 4);
}
