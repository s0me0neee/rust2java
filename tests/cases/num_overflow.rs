// `+`, `-` and `*` past the range of each type wrap, as in a release build.
#![allow(arithmetic_overflow)]
#![cfg_attr(rustfmt, rustfmt_skip)]
fn main() {
    let v: [i8; 4] = [i8::MIN, i8::MAX, 3, i8::MAX / 2 + 1]; for a in v { for b in v { print!("{} {} {} ", a + b, a - b, a * b); let mut c = a; c += b; c -= 7; c *= b; print!("{c}, "); } } println!();
    let v: [i16; 4] = [i16::MIN, i16::MAX, 3, i16::MAX / 2 + 1]; for a in v { for b in v { print!("{} {} {} ", a + b, a - b, a * b); let mut c = a; c += b; c -= 7; c *= b; print!("{c}, "); } } println!();
    let v: [i32; 4] = [i32::MIN, i32::MAX, 3, i32::MAX / 2 + 1]; for a in v { for b in v { print!("{} {} {} ", a + b, a - b, a * b); let mut c = a; c += b; c -= 7; c *= b; print!("{c}, "); } } println!();
    let v: [i64; 4] = [i64::MIN, i64::MAX, 3, i64::MAX / 2 + 1]; for a in v { for b in v { print!("{} {} {} ", a + b, a - b, a * b); let mut c = a; c += b; c -= 7; c *= b; print!("{c}, "); } } println!();
    let v: [i128; 4] = [i128::MIN, i128::MAX, 3, i128::MAX / 2 + 1]; for a in v { for b in v { print!("{} {} {} ", a + b, a - b, a * b); let mut c = a; c += b; c -= 7; c *= b; print!("{c}, "); } } println!();
    let v: [u8; 4] = [u8::MIN, u8::MAX, 3, u8::MAX / 2 + 1]; for a in v { for b in v { print!("{} {} {} ", a + b, a - b, a * b); let mut c = a; c += b; c -= 7; c *= b; print!("{c}, "); } } println!();
    let v: [u16; 4] = [u16::MIN, u16::MAX, 3, u16::MAX / 2 + 1]; for a in v { for b in v { print!("{} {} {} ", a + b, a - b, a * b); let mut c = a; c += b; c -= 7; c *= b; print!("{c}, "); } } println!();
    let v: [u32; 4] = [u32::MIN, u32::MAX, 3, u32::MAX / 2 + 1]; for a in v { for b in v { print!("{} {} {} ", a + b, a - b, a * b); let mut c = a; c += b; c -= 7; c *= b; print!("{c}, "); } } println!();
    let v: [u64; 4] = [u64::MIN, u64::MAX, 3, u64::MAX / 2 + 1]; for a in v { for b in v { print!("{} {} {} ", a + b, a - b, a * b); let mut c = a; c += b; c -= 7; c *= b; print!("{c}, "); } } println!();
    let v: [u128; 4] = [u128::MIN, u128::MAX, 3, u128::MAX / 2 + 1]; for a in v { for b in v { print!("{} {} {} ", a + b, a - b, a * b); let mut c = a; c += b; c -= 7; c *= b; print!("{c}, "); } } println!();
}
