// i128 / u128 From/TryFrom/into, overflowing and shift-checked methods, bytes and bit tricks.
use std::convert::TryFrom;

fn mul_wide(a: i64, b: i64) -> i128 {
    i128::from(a) * i128::from(b)
}

fn main() {
    let w = mul_wide(i64::MAX, 3);
    let u = u128::from(u64::MAX) + u128::from(7u32);
    let c = i128::from(b'A') + i128::from(true);
    println!("{} {} {}", w, u, c);
    println!("{} {:?}", i64::try_from(w).is_err(), i64::try_from(w / 1_000_000_000_000).ok());
    println!("{:?} {:?}", u32::try_from(u128::from(5u8)).ok(), u8::try_from(300u128).is_err());
    println!("{:?} {:?}", u128::try_from(-1i128).is_err(), i128::try_from(u128::MAX).is_ok());
    let into: i128 = 42i32.into();
    println!("{}", into);

    println!("{:?} {:?}", u128::MAX.overflowing_add(1), 5i128.overflowing_sub(7));
    println!("{:?} {:?}", i128::MAX.overflowing_mul(2), 3u128.overflowing_neg());
    println!("{:?} {:?} {:?}", 1u128.checked_shl(127), 1u128.checked_shl(128), 8i128.checked_shr(2));
    println!("{} {}", 1u128.wrapping_shl(130), (-16i128).wrapping_shr(2));
    println!("{:?}", 258u128.to_be_bytes()[14..].to_vec());
    println!("{} {}", u128::from_be_bytes([0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 2]), i128::from_str_radix("-ff", 16).unwrap());
    println!("{} {} {}", 6u128.next_power_of_two(), 100u128.reverse_bits() >> 120, 0x1234u128.swap_bytes() >> 112);
    println!("{} {} {}", (-7i128).rem_euclid(3), (-7i128).div_euclid(3), 7u128.midpoint(10));
    println!("{} {}", i128::MAX.unsigned_abs(), (-5i128).unsigned_abs());
    println!("{:?} {:?}", 7u128.checked_next_power_of_two(), 10i128.checked_rem(0));
}
