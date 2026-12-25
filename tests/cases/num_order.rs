fn n(x: i32) -> i32 {
    print!("{x} ");
    x
}

fn u(x: usize) -> usize {
    print!("{x} ");
    x
}

fn s(x: &str) -> String {
    print!("{x} ");
    x.to_string()
}

fn main() {
    println!("{:?}", n(5).max(n(3)));
    println!("{:?}", n(5).min(n(3)));
    println!("{:?}", n(5).clamp(n(1), n(4)));
    println!("{:?}", n(2).pow(n(3) as u32));
    println!("{:?}", n(7).rem_euclid(n(4)));
    println!("{:?}", n(7).div_euclid(n(2)));
    println!("{:?}", n(9).wrapping_add(n(1)));
    println!("{:?}", n(9).checked_add(n(1)));
    println!("{:?}", n(9).checked_div(n(0)));
    println!("{:?}", n(9).checked_sub(n(1)));
    println!("{:?}", n(9).saturating_mul(n(3)));
    println!("{:?}", n(9).overflowing_add(n(3)));
    println!("{:?}", n(9).abs_diff(n(12)));
    println!("{:?}", n(-9).signum());
    println!("{:?}", n(6).cmp(&n(5)));
    println!("{:?}", n(6).partial_cmp(&n(5)));
    println!("{:?}", i32::max(n(1), n(2)));
    println!("{:?}", i32::pow(n(2), n(3) as u32));
    println!("{:?}", std::cmp::max(n(4), n(6)));
    println!("{:?}", std::cmp::min(n(4), n(6)));
    println!("{:?}", u(5).saturating_sub(u(7)));
    println!("{:?}", u(5).checked_sub(u(7)));
    println!("{:?}", u(9).div_ceil(u(4)));
    println!("{:?}", u(9).is_multiple_of(u(3)));
    println!("{:?}", u(5).abs_diff(u(8)));
    println!("{:?}", (n(3) as f64).powi(n(2)));
    println!("{:?}", (n(3) as f64).max(n(9) as f64));
    println!("{:?}", (n(3) as f64).atan2(n(9) as f64));
    println!("{:?}", (n(3) as f64).mul_add(n(2) as f64, n(1) as f64));
    println!("{:?}", (n(7) as u32).rotate_left(n(2) as u32));
    println!("{:?}", (n(7) as u8).wrapping_sub(n(9) as u8));
    println!("{:?}", (n(7) as u64).pow(n(2) as u32));
    println!("{:?}", n(1) + n(2) * n(3));
    println!("{:?}", n(1) < n(2) && n(3) > n(4));
    println!("{:?}", n(1) > n(2) || n(3) > n(2));
    println!("{:?}", n(1) << n(3));
    println!("{:?}", (n(3), n(4)) < (n(3), n(5)));
    println!("{:?}", [n(1), n(2)] == [n(1), n(3)]);
    println!("{:?}", char::from_digit(n(7) as u32, n(10) as u32));
    println!("{:?}", i64::from_str_radix(&s("ff"), n(16) as u32));
}
