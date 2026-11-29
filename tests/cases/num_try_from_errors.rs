// TryFromIntError: Display and Debug of a failed conversion, both directions, 64- and 128-bit.
fn main() {
    let a = u8::try_from(300i32);
    let b = i8::try_from(-200i64);
    let c = i32::try_from(u64::MAX);
    let d = u32::try_from(-5i128);
    let e = i64::try_from(i128::MAX);
    println!("{:?} {:?} {:?} {:?} {:?}", a, b, c, d, e);
    for r in [a.map(i64::from), b.map(i64::from)] {
        match r {
            Ok(v) => println!("ok {}", v),
            Err(err) => println!("error: {}", err),
        }
    }
    println!("{:?} {}", u16::try_from(7u8), i8::try_from(1u64).unwrap());
}
