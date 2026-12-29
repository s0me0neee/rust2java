#![allow(arithmetic_overflow, overflowing_literals)]
fn main() {
    let a: u8 = 200;
    let b: u8 = 100;
    println!(
        "{} {} {}",
        a.wrapping_add(b),
        a.saturating_add(b),
        a.wrapping_mul(3)
    );
    println!(
        "{:?} {:?} {:?}",
        a.checked_add(b),
        a.checked_sub(b),
        a.overflowing_add(b)
    );
    let c: i8 = 100;
    println!(
        "{} {} {}",
        c.wrapping_add(100),
        c.saturating_add(100),
        (c as i32 * 2) as i8
    );
    println!("{:?}", c.checked_mul(2));
    println!("{} {} {}", -128i8 as u8, 200u8 as i8, 300i32 as u8);
    println!("{} {}", !a, !c);
    let d: u16 = 60_000;
    println!(
        "{} {} {} {}",
        d.wrapping_add(d),
        d as i16,
        d as u32 * 2,
        d << 1
    );
    let e: i16 = -30_000;
    println!(
        "{} {} {}",
        e.wrapping_sub(10_000),
        e as u16,
        e.unsigned_abs()
    );
    println!("{} {} {}", a << 1, a >> 1, a.rotate_left(1));
    println!("{:x} {:08b} {:?}", a, b, [a, b]);
    let mut s = 0u8;
    for x in [250u8, 10, 20] {
        s = s.wrapping_add(x);
    }
    println!("{s}");
    println!("{} {}", i8::MIN, u16::MAX);
    println!("{}", i32::MAX.wrapping_add(1));
    println!("{:?} {:?}", i32::MIN.checked_abs(), i32::MAX.checked_mul(2));
    println!("{}", (3_000_000_000u32 as i32));
    println!("{}", (1u16 << 15) as i16);
    println!("{}", i64::MAX.wrapping_add(1));
    println!("{}", i64::MIN.wrapping_neg());
}
