use std::num::Wrapping;
#[derive(Debug, Clone, Copy)]
struct Bits(u16);
impl Bits {
    fn high(self) -> u16 { self.0 >> 12 }
    fn step(&mut self) -> u16 { self.0 >>= 1; self.0 ^= 0x8000; self.0 }
}
fn main() {
    let x: u16 = 0xBEEF;
    println!("{} {} {}", x >> 1, x >> 15, (x >> 4) as u8);
    let mut y = x;
    y >>= 3;
    println!("{y} {}", y << 3);
    println!("{:?} {:?} {}", x.checked_shr(2), x.checked_shr(16), x.wrapping_shr(17));
    println!("{:?} {}", x.overflowing_shr(18), x.rotate_right(4));
    let mut b = Bits(0xF00F);
    println!("{} {} {} {b:?}", b.high(), b.step(), b.step());
    let mut v = vec![0xFFFFu16, 0x8000, 7];
    v[1] >>= 2;
    println!("{:?} {}", v.iter().map(|n| n >> 1).collect::<Vec<_>>(), v[1]);
    println!("{} {}", (Wrapping(0x9000u16) >> 4).0, x >> 1 > 0x5000);
    let mut lfsr = 0xACE1u16;
    let mut n = 0u32;
    loop {
        let bit = (lfsr ^ (lfsr >> 2) ^ (lfsr >> 3) ^ (lfsr >> 5)) & 1;
        lfsr = (lfsr >> 1) | (bit << 15);
        n += 1;
        if lfsr == 0xACE1 { break; }
    }
    println!("{n}");
    println!("{} {}", 0x8000u16.leading_zeros(), 0xFF00u16 / 3);
    println!("{} {}", 0x80u8 >> 3, -7i16 >> 1);
}
