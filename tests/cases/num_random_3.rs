// Generated: random integer expressions over every type, none of which overflow.
#![allow(warnings, arithmetic_overflow, unconditional_panic)]
#![cfg_attr(rustfmt, rustfmt_skip)]
struct Pair<A, B> { a: A, b: B }
fn big_of<T: PartialOrd>(a: T, b: T) -> T { if a >= b { a } else { b } }
fn f0(p0: i64, p1: i32, p2: u128, p3: u16) -> u32 {
    let x0 = ((1009u32 != (3 as u32)) as i64) - (if 255u64 <= 200u64 { p0.saturating_pow(1) } else { p0.clamp(20, 100) });
    let x1 = (x0 as i64).wrapping_sub(x0.wrapping_shl(55)) + (1i128.overflowing_sub((1 as i128)).0 as i64);
    let x2 = (((x1 == p0) as usize) as i64) << 6;
    let mut x3: u32 = (3 as u32);
    x3 >>= 1;
    println!("f0: {:?} {:>6} {:04} {:08b}", x0, x1, x2, x3);
    x3
}
fn f1(p0: i128, p1: u8, p2: i64) -> i64 {
    let x0 = ((if p2 > p2 { p0 / p0 } else { p0 }) as u32);
    let x1 = 1usize.abs_diff((31 as usize)).clamp(20, 120) * (31usize & 16777619usize);
    let x2 = 1009u64.pow(4);
    let x3: isize = 1000003isize.checked_sub(10isize).unwrap_or(255isize).checked_mul(128isize * (127 as isize)).unwrap_or(65535isize).wrapping_sub((((200 as u64) + x2) as isize));
    let x4: i64 = p2;
    println!("f1: {:?} {} {} {} {}", x0, x1, x2, x3, x4);
    x4
}
fn f2(p0: i64, p1: i128) -> u8 {
    let mut x0 = ((100i8 <= 100i8) as usize); for i in 0..2usize { x0 = (x0 + (i as usize)) ^ 255usize; }
    let q1 = 1000isize != 1009isize.abs();
    let q2 = (100 as u32) >= 2u16.leading_zeros();
    let q3 = p0.overflowing_sub(100i64).0 >= (7i8.leading_zeros() as i64);
    let x4 = (((x0 | (3 as usize)) > 7usize.max(x0)) as u32);
    let x5: u8 = ((0 as u8).min(128u8).overflowing_mul((3u64 as u8)).0 as u8);
    println!("f2: {} {} {} {} {} {}", x0, x4, x5, q1, q2, q3);
    x5
}
fn f3(p0: usize, p1: u128, p2: u8, p3: i64, p4: isize) -> usize {
    let x0 = ((2i16.rotate_right(8).trailing_zeros() as i64) as u64);
    let l1: Vec<isize> = vec![(if 65536usize != 100usize { p4 } else { 5isize }), p4.max(p4), (x0 as isize)];
    let x1 = l1.iter().fold(0isize, |a, b| a.wrapping_add(*b));
    let x2: usize = ((256u16 & 31u16).count_ones() as usize) * p0;
    let q3 = p3.wrapping_mul(p3) >= ((256u32 > 1009u32) as i64);
    let h4 = ((10i8.leading_zeros() as u64) << ((256 as i32) & 15)) as usize;
    let x4 = (h4 & 7) + (h4 % 10);
    let l5: Vec<u16> = vec![128u16, 5u16];
    let x5 = l5.iter().filter(|&&x| x > 31u16 % 128u16).count();
    println!("f3: {} {} {:?} {} {} {}", x0, x1, x2, x4, x5, q3);
    x5
}
fn f4(p0: u32, p1: u8, p2: u64) -> i16 {
    let l0: Vec<i128> = vec![4294967295i128 % 1000003i128, (1000i64 as i128), 4294967295i128.saturating_mul(65536i128), 4294967295i128];
    let x0 = *l0.iter().max().unwrap();
    let q1 = 1099511627776i64.checked_div(200i64).unwrap_or(1i64) != (5i32 as i64);
    let x2: usize = [31i32, 1000i32 >> (p0 & 15), (1000003usize as i32)].iter().map(|&x| x as usize).sum();
    let x3: i16 = (if (p2 as i16) < 200i16 { ((128 as i16) & 7i16) / (if 127i64 != 100i64 { 1009i16 } else { 256i16 }) } else { ((p2.leading_zeros() as usize) as i16) });
    println!("f4: {:08b} {} {:08b} {}", x0, x2, x3, q1);
    x3
}
fn f5(p0: u64, p1: u32, p2: i32, p3: u32, p4: u16) -> u64 {
    let x0 = (((65535isize as u16) | p4.checked_sub(p4).unwrap_or(p4)) as u64);
    let x1: u32 = ((10i8 * 7i8) - 5i8.pow(0)).trailing_zeros();
    let l2: Vec<usize> = vec![(2u8 as usize), (p0.count_zeros() as usize), 3usize | 256usize, (4294967295i64.leading_zeros() as usize)];
    let x2 = *l2.iter().max().unwrap();
    let x3 = (((1009i16 >= 5i16) as u32) as u64);
    println!("f5: {} {:X} {} {}", x0, x1, x2, x3);
    x3
}
fn f6(p0: u64, p1: i64) -> u8 {
    let x0: u16 = ((31 as u16) ^ ((100 as u16) ^ (100 as u16))).rem_euclid(((if 10u128 == 4294967295u128 { (1009 as u32) } else { 10u32 }) as u16));
    let o1: Option<u128> = Some(256u128.checked_div(7u128).unwrap_or(127u128).rem_euclid(1099511627776u128)); let x1 = o1.unwrap_or(0);
    let mut x3 = (65536isize as i32) - 65536i32.reverse_bits();
    x3 >>= 9;
    x3 |= ((100u8 <= 127u8) as i32);
    let x4: u8 = (p0 as u8);
    let x6 = (x3.swap_bytes() as u8) + ((x3 - (65535 as i32)).leading_zeros() as u8);
    println!("f6: {:08b} {:04} {} {:x} {}", x0, x1, x3, x4, x6);
    x6
}
fn f7(p0: u32, p1: u32, p2: u64, p3: u32) -> usize {
    let s0 = Pair { a: 16777619usize - (255usize + 2usize), b: 200usize }; let x0 = s0.a;
    let (t1, x1): (i32, usize) = (3i32.min(2i32).wrapping_mul((if p3 > p3 { (16777619 as i32) } else { (256 as i32) })), (x0 & x0) * (16777619i128.trailing_zeros() as usize));
    let mut m2: std::collections::BTreeMap<i16, i16> = std::collections::BTreeMap::new(); m2.insert((1000i64 as i16), ((200 as u64) as i16)); *m2.entry(((200 as u64) as i16)).or_insert(200i16) ^= 1; let x2 = *m2.values().max().unwrap();
    let h3 = ((if 1009u16 == 100u16 { 200i32 } else { 10i32 }).count_zeros() as u64) as usize;
    let x3 = ((h3 >> 10) & 1) + (h3.count_ones() as usize);
    println!("f7: {} {} {} {} {} {}", x0, x1, x2, x3, s0.b, t1);
    x3
}
fn f8(p0: u32, p1: u64) -> u32 {
    let x0 = 2i8;
    let x1 = 256usize;
    let x2: u32 = (((5i32 + 65536i32).count_ones() as usize) as u32);
    println!("f8: {:?} {} {:#x}", x0, x1, x2);
    x2
}
fn f9(p0: u16, p1: i16) -> u8 {
    let x0 = 128i64 / ((128usize - 1usize) as i64);
    let x1 = ((31000000217i128.saturating_pow(3) >> 9).leading_zeros() as u8);
    let x2 = ((((128 as u8) + x1) as u64) as u16);
    let x3 = (((255u32 < 4294967295u32) as u64) as u8);
    println!("f9: {:>6} {:>6} {:#x} {}", x0, x1, x2, x3);
    x3
}
fn f10(p0: u8, p1: u8) -> u128 {
    let l0: Vec<i32> = vec![16777619i32 + 256i32, 3i32 ^ 1i32, (128 as i32) - 1i32, 128i32];
    let x0 = l0.iter().fold(0i32, |a, b| a.wrapping_add(*b));
    let l1: Vec<u16> = vec![65535u16.wrapping_add((7 as u16)), 31u16];
    let x1 = l1[(p0.min(p0) % 2) as usize];
    let o2: Option<i8> = Some(((16777619u64.trailing_zeros() as u64).count_ones() as i8)); let x2 = o2.unwrap_or(0);
    let x3: u128 = ((100usize + 1009usize) as u128) >> ((if x0 < x0 { (256 as i32) } else { x0 }) & 3);
    println!("f10: {:X} {} {:X} {:X}", x0, x1, x2, x3);
    x3
}
fn f11(p0: i16, p1: usize, p2: isize) -> u32 {
    let x0: i32 = 128i32 << 9;
    let x1: u32 = (((16777619 as u32) % 4294967295u32) / (256u32 / (256 as u32))) - (16777619i64 >> 16).count_ones();
    let q2 = (x0 - x0) <= (x0 % 2i32);
    let x3: i128 = ((if 1009u64 == (127 as u64) { 1i8 } else { 0i8 }).checked_div((if 31u64 < (3 as u64) { 31i8 } else { 1i8 })).unwrap_or(127i8).trailing_zeros() as i128);
    let mut x4: u32 = (2i64 as u32) - x1.abs_diff(x1);
    x4 *= (x1 as u32);
    println!("f11: {:b} {:X} {} {} {}", x0, x1, x3, x4, q2);
    x4
}
fn f12(p0: i128, p1: u128) -> isize {
    let x0 = ((0i64 & 2147483648i64) * 200i64.saturating_pow(0)) - ((p1 < p1) as i64);
    let x1 = 200isize - ((127u32 << ((127 as u32) & 7)) as isize);
    let q2 = (31 as u32).div_euclid(10u32) > (1000003u32 % 1000u32);
    println!("f12: {} {} {}", x0, x1, q2);
    x1
}
fn f13(p0: u64, p1: i32) -> i32 {
    let x1 = (((256usize == 10usize) as u64).trailing_zeros() as i64);
    let l2: Vec<usize> = vec![((p0 as usize) >> 49) & 15, 16777619usize, 128usize * 16777619usize, 16777619usize ^ (256 as usize)];
    let x2 = l2[(((5 as u8) * 1u8) % 4) as usize];
    let x3 = ((256u64 as u64).count_zeros() as i16) >> (31u8.saturating_pow(0) & 7);
    let q4 = (x1 as u64) != ((127 as usize) as u64);
    let mut x5 = (5u128.saturating_mul(1009u128).count_ones() as i32);
    x5 |= (p1 as i32);
    x5 ^= p1.saturating_pow(1);
    println!("f13: {:?} {} {:x} {} {}", x1, x2, x3, x5, q4);
    x5
}
fn f14(p0: u8, p1: i128, p2: i32, p3: u128, p4: u64) -> u128 {
    let x0 = (((p0 / 31u8) as i128) as i8);
    let o1: Option<i128> = Some(((p0 == p0) as i128) * ((p4 > p4) as i128)); let x1 = o1.unwrap_or(0);
    let s2 = Pair { a: (if p4 == p4 { ((2 as usize) as u128) } else { 2u128.wrapping_add(p3) }), b: (1000u16 << ((65536 as u32) & 7)) ^ (31isize as u16) }; let x2 = s2.a;
    let l3: Vec<isize> = vec![127isize.pow(4), (10u128 as isize)];
    let x3 = *l3.iter().min().unwrap();
    let mut n4 = 256i16 + 255i16; let mut x4: i16 = 0; while n4 > 0 { x4 ^= n4 % 10; n4 /= 10; }
    let x5 = p3.pow(0).saturating_sub(x2 << 15) << 11;
    println!("f14: {:#x} {} {:x} {:04} {:>6} {} {:#x}", x0, x1, x2, x3, x4, x5, s2.b);
    x5
}
fn f15(p0: i16, p1: i64, p2: isize, p3: u8) -> isize {
    let x0 = (p3 & ((65535i128 <= 1i128) as u8)) ^ (((10u32 >= 200u32) as u8) / p3);
    let h1 = (((200 as u32).count_zeros() as u64) >> (4294967295u32 & 3)) as usize;
    let x1 = ((h1 ^ 1000) % 1000) + ((h1 + 0) as u64 as usize & 255);
    let x2 = (1i8.wrapping_mul(5i8) / (p1 as i8)).saturating_add((127u32 as i8) >> 7);
    let o3: Option<isize> = Some((p0.count_zeros() as isize)); let x3 = o3.unwrap_or(0);
    println!("f15: {} {} {} {:>6}", x0, x1, x2, x3);
    x3
}
fn f16(p0: u128, p1: i16, p2: u8, p3: i32) -> usize {
    let x0: u32 = (!65536u32.saturating_pow(1)).wrapping_sub(((1000u64 as i32) as u32));
    let mut x1 = ((p3 << 2) as i64);
    x1 %= 100i64.saturating_add(1i64);
    x1 %= 1099511627776i64 >> (x0 & 15);
    x1 <<= 10;
    let mut x2: u16 = (if p3 != 2i32 { (1009u64 as u16) } else { (p3 as u16) });
    x2 <<= 4;
    x2 ^= 31u16 + 10u16;
    x2 &= (if x0 <= x0 { (256 as u16) } else { 0u16 });
    let x3 = (if p3 == p3 { x1 - x1 } else { (p3 as i64) }) * (-(if 256usize != 16777619usize { x1 } else { x1 }));
    let h4 = (if p0 == p0 { 0u64 } else { (if p3 > p3 { 3u64 } else { (1000003 as u64) }) }) as usize;
    let x4 = ((h4 + 0) as u64 as usize & 1) + (h4 / 10 % 2);
    println!("f16: {} {} {:04} {:08b} {:?}", x0, x1, x2, x3, x4);
    x4
}
fn f17(p0: i64, p1: u64, p2: i64, p3: u32) -> i16 {
    let x0 = ((31u8 + 31u8) as u128) ^ (if 100isize < 7isize { 127u128 } else { (65536 as u128) }).swap_bytes();
    let x1 = (p2.checked_div(p0).unwrap_or(p2).signum() as i64);
    let x2 = x0 ^ ((x0 ^ x0) - (x0 ^ x0));
    let x3 = 100i16;
    println!("f17: {} {} {} {}", x0, x1, x2, x3);
    x3
}
fn f18(p0: usize, p1: i64, p2: u8, p3: u32, p4: u32) -> u32 {
    let x0: usize = [16777619i32.checked_add(65535i32).unwrap_or(127i32), 200i32.checked_sub(31i32).unwrap_or(3i32), ((16777619 as u64) as i32)].iter().map(|&x| x as usize).sum();
    let mut x1: u32 = (p3 - p3) & (p1 as u32);
    x1 &= p4;
    x1 %= (2147483648u128 as u32);
    let x2: u16 = (5u16 ^ (1u16 & 1000u16)) << 1;
    let l3: Vec<u8> = vec![127u8.wrapping_neg(), (p2 as u8), p2 | p2];
    let mut s3 = l3.clone(); s3.sort(); let x3 = s3[1];
    let o4: Option<u64> = Some((if (200 as u64) < 2147483648u64 { 7u64 } else { 128u64 }) * (p1.count_zeros() as u64)); let x4 = o4.unwrap_or(0);
    let mut x5 = (127i32 as u32).min((128i16 as u32));
    x5 += p4.wrapping_mul(p4);
    println!("f18: {} {:?} {} {} {:#x} {:X}", x0, x1, x2, x3, x4, x5);
    x5
}
fn f19(p0: i8, p1: usize, p2: u128) -> i64 {
    let mut x0: i32 = ((31u64 ^ (1000 as u64)) as i32);
    x0 %= 1000i32.wrapping_add(1009i32);
    x0 ^= (127i32.trailing_zeros() as i32);
    let x1 = 127u8;
    let s2 = Pair { a: (p1 as i64) - (65536i64 * 31i64), b: (10u8 / 3u8) * ((3 as i64) as u8) }; let x2 = s2.a;
    let x3: i32 = x0.overflowing_sub(x0).0.wrapping_mul((p0.count_zeros() as i32)) << (x0.overflowing_add(x0).0 & 7);
    let mut x4: u8 = 3u8.max(0u8) * ((65535 as u64).trailing_zeros() as u8);
    x4 &= x1.checked_add(x1).unwrap_or(x1);
    x4 %= x1 + x1;
    let (t5, x5): (u128, isize) = (p2 % (256u32 as u128), (3u64.count_zeros() as isize).checked_mul(10isize.checked_div(200isize).unwrap_or(5isize)).unwrap_or(255isize));
    let mut x6 = (x2 & x2) * x2;
    x6 ^= (x3 as i64);
    println!("f19: {:08b} {} {} {} {} {} {:X} {:x} {:>6}", x0, x1, x2, x3, x4, x5, x6, s2.b, t5);
    x6
}
fn f20(p0: isize, p1: usize, p2: u64, p3: i64) -> i32 {
    let (t0, x0): (i64, i64) = ((p1 as i64).reverse_bits(), (5i32 as i64) << (200i32 & 7));
    let x1: usize = [(0u8 as i32), ((p1 != p1) as i32), 31i32.checked_div(1i32).unwrap_or(100i32)].iter().map(|&x| x as usize).sum();
    let mut x3: i32 = (255u16 as i32).reverse_bits();
    x3 -= (p0 as i32);
    let mut x4: isize = (1009u32 as isize) - p0;
    x4 += p0.wrapping_add(p0);
    x4 /= p0;
    x4 /= p0;
    let mut x5: i32 = x3.wrapping_shl(23) + x3;
    x5 %= (x3 as i32);
    x5 |= x3;
    println!("f20: {} {} {} {:04} {:b} {}", x0, x1, x3, x4, x5, t0);
    x5
}
fn f21(p0: isize, p1: i8, p2: u64, p3: u128) -> i8 {
    let h0 = (((200 as u8).leading_zeros() as i64).count_zeros() as u64) as usize;
    let x0 = ((h0 + 0) as u64 as usize & 1) + (h0 / 7 % 2);
    let s1 = Pair { a: ((200 as i64) as i128) - (100u8 as i128), b: 31u8.wrapping_shl(7) & 255u8 }; let x1 = s1.a;
    let l2: Vec<i64> = vec![1009i64 - 200i64, 16777619i64 / 255i64, 2147483648i64.wrapping_pow(0), 100i64];
    let x2 = *l2.iter().min().unwrap();
    let x3: u8 = (((10u32 < 7u32) as u8) + 255u8.saturating_sub(5u8)).overflowing_add(((if x2 <= x2 { p1 } else { 31i8 }) as u8)).0;
    let x4: i16 = -((7i16 - 3i16) % (if x2 == 10i64 { 3i16 } else { 1000i16 }));
    let mut x5: i8 = p1; for i in 1..=6 { x5 = x5.wrapping_mul(2i8).wrapping_add(i as i8); x5 ^= x5 >> 3; }
    println!("f21: {} {:04} {:X} {:x} {} {} {}", x0, x1, x2, x3, x4, x5, s1.b);
    x5
}
fn f22(p0: i32, p1: u32, p2: isize, p3: usize) -> u64 {
    let mut x0: i64 = 256i64.wrapping_add(128i64) - (1000003i64 & 4294967295i64);
    x0 |= 1000003i64.saturating_sub(1i64);
    x0 <<= 18;
    x0 >>= 15;
    let x1: usize = ((2i8 < 31i8) as usize).checked_sub((if 65536usize > p3 { (255 as usize) } else { p3 }) ^ (p1.count_ones() as usize)).unwrap_or(p3);
    let l2: Vec<i32> = vec![p0, -p0];
    let x2 = l2[((10 as u64) % 2) as usize];
    let x3 = 65535u64;
    let q4 = (3i8 + 1i8) <= 5i8;
    let q5 = (p2 as u32) == (7u8 as u32);
    println!("f22: {} {} {:?} {} {} {}", x0, x1, x2, x3, q4, q5);
    x3
}
fn f23(p0: u64, p1: u128, p2: u32) -> i32 {
    let l0: Vec<i64> = vec![(((100 as i16) <= 128i16) as i64), 256i64.reverse_bits()];
    let x0 = *l0.iter().max().unwrap();
    let x1: isize = 7isize;
    let h2 = (((2147483648u64 >= p0) as u128).trailing_zeros() as u64) as usize;
    let x2 = (h2 / 7 % 8) + ((h2 + 0) as u64 as usize & 7);
    let o3: Option<i16> = Some(((128u8 - 1u8).count_zeros() as i16)); let x3 = o3.unwrap_or(0);
    let x4: usize = ((1009i128.count_zeros() as usize) & (10u16.leading_zeros() as usize)).wrapping_mul((if 10i32 != (65535 as i32) { x2 } else { x2.abs_diff(x2) }));
    let x5 = (4294967295u32.leading_zeros() as i32);
    println!("f23: {:?} {} {} {:?} {:?} {}", x0, x1, x2, x3, x4, x5);
    x5
}
fn f24(p0: u8, p1: u8, p2: u16) -> u128 {
    let x0: i128 = (1usize.saturating_mul((128 as usize)).checked_mul(200usize.rem_euclid(5usize)).unwrap_or(7usize) as i128);
    let x1: i64 = (p0 as i64);
    let x2 = (1009 as i32);
    const C3: i16 = (100 as i16); let x3 = 200i16.wrapping_pow(0) ^ C3;
    let x4 = (((7u64 as usize) % 10) * (128i64.count_ones() as usize)).clamp(100, 120);
    let l5: Vec<u128> = vec![10u128.wrapping_sub(10u128), (p1.trailing_zeros() as u128), 1u128 / 100u128, (0u8 as u128)];
    let x5 = l5.iter().fold(0u128, |a, b| a.wrapping_add(*b));
    println!("f24: {} {:08b} {:b} {} {} {}", x0, x1, x2, x3, x4, x5);
    x5
}
fn f25(p0: u128, p1: i8, p2: i64) -> u32 {
    let x0: i32 = !255i32.wrapping_shl(11).saturating_pow(2);
    let h1 = (2147483648u64 >> (x0 & 15)).overflowing_add((1000u64.count_ones() as u64)).0 as usize;
    let x1 = (h1 % 3) + (h1 & 255);
    let x2: i32 = (x0 - x0.wrapping_add(x0)).checked_add(((255u32 != (5 as u32)) as i32) - ((10u8 != 7u8) as i32)).unwrap_or(x0);
    let x3 = p2.reverse_bits();
    let l4: Vec<i128> = vec![(255i32 as i128), 7i128 * 256i128];
    let mut s4 = l4.clone(); s4.sort(); let x4 = s4[1];
    const C5: u32 = 2u32; let x5 = (200u32 >> 19) ^ C5;
    println!("f25: {} {} {} {} {:>6} {:X}", x0, x1, x2, x3, x4, x5);
    x5
}
fn f26(p0: i32, p1: i16, p2: i8) -> i32 {
    let l0: Vec<i8> = vec![p2 - p2, 31i8.checked_div(7i8).unwrap_or((1 as i8)), (31000000217u128 as i8), (0i64 as i8)];
    let x0 = *l0.iter().max().unwrap();
    let x1: i128 = [31u16 >> (p0 & 15), 31u16.swap_bytes(), 255u16.wrapping_shl(6)].iter().map(|&x| x as i128).sum();
    let x2: i32 = ((127isize.saturating_sub(5isize) ^ (1000 as isize)) as i32);
    let q3 = 2147483648i64.clamp(0, 5) != 128i64.wrapping_neg();
    let q5 = ((7 as u128).count_zeros() as i64) != (2i64 << 3);
    println!("f26: {:#x} {} {:08b} {} {}", x0, x1, x2, q3, q5);
    x2
}
fn f27(p0: u32, p1: u32, p2: u64, p3: u32, p4: u32) -> u128 {
    let x0 = (((5i32 < 10i32) as i32).count_zeros() as i32);
    let mut x1: u64 = (if 100i16 <= 0i16 { p2 } else { p2 }); for i in 1..=5 { x1 = x1.wrapping_mul(255u64).wrapping_add(i as u64); x1 ^= x1 >> 3; }
    let l2: Vec<i64> = vec![5i64 * 255i64, 4294967295i64];
    let x2 = *l2.iter().max().unwrap();
    let x3 = (if (if 10isize > 255isize { (100 as i8) } else { 1i8 }) <= ((31 as i8) + 1i8) { ((65535u16.count_ones() as u64) as i8) } else { 10i8 });
    let h4 = ((100usize as u8) as u64) as usize;
    let x4 = (h4.count_ones() as usize) + (h4 / 7 % 2);
    let x5 = (p1.saturating_mul(p1) as u128).abs_diff(128u128);
    println!("f27: {:04} {} {:X} {} {:?} {}", x0, x1, x2, x3, x4, x5);
    x5
}
fn f28(p0: i32, p1: u8, p2: u32, p3: u8) -> i64 {
    let mut n0 = 4294967295u64 + 31u64; let mut x0: u64 = 0; while n0 > 0 { x0 ^= n0 % 10; n0 /= 10; }
    let q1 = (1000003 as usize) < (if 5usize > 1000003usize { 1000usize } else { (16777619 as usize) });
    let x2: i64 = (((1009 as i64) * 65535i64) + (if 3u32 < p2 { (31 as i64) } else { 4294967295i64 })) + ((100i64.count_zeros() as usize) as i64);
    println!("f28: {} {} {}", x0, x2, q1);
    x2
}
fn f29(p0: u32, p1: isize, p2: u16) -> isize {
    let x0: i64 = (if 100u128 > (1i32 as u128) { (7i64 - 65536i64) & (128usize as i64) } else { ((7i64 - 0i64) as i64) });
    let q1 = 100u8 > 31u8.saturating_add(3u8);
    let l2: Vec<isize> = vec![(1000 as isize) - p1, (if 1000i32 <= 128i32 { p1 } else { p1 })];
    let x2 = *l2.iter().max().unwrap();
    let q3 = (128usize as isize) == (1009i128 as isize);
    println!("f29: {} {:?} {} {}", x0, x2, q1, q3);
    x2
}
fn main() {
    println!("= {}", f0(9223372036854775807, -2, 2, 99));
    println!("= {}", f1(85070591730234615865843651857942052863, 255, i64::MIN));
    println!("= {}", f1(-4, 64, 99));
    println!("= {}", f1(2, 254, 9223372036854775806));
    println!("= {}", f2(4611686018427387903, -85070591730234615865843651857942052864));
    println!("= {}", f2(-4611686018427387904, 170141183460469231731687303715884105726));
    println!("= {}", f2(-2, -1));
    println!("= {}", f3(1, 340282366920938463463374607431768211455, 1, 0, 0));
    println!("= {}", f4(15, 7, 18446744073709551614));
    println!("= {}", f4(1, 0, 18446744073709551615));
    println!("= {}", f5(2, 7, 2, 0, 65535));
    println!("= {}", f5(7, 0, 2, 4294967295, 35401));
    println!("= {}", f6(7, -4611686018427387904));
    println!("= {}", f6(0, 99));
    println!("= {}", f7(133929921, 4294967295, 0, 4294967294));
    println!("= {}", f8(1, 9223372036854775807));
    println!("= {}", f8(1, 0));
    println!("= {}", f8(2147483647, 2));
    println!("= {}", f9(7, -16384));
    println!("= {}", f9(46290, 0));
    println!("= {}", f10(0, 200));
    println!("= {}", f11(99, 1, 0));
    println!("= {}", f12(i128::MIN, 2));
    println!("= {}", f12(45325, 1));
    println!("= {}", f12(99, 0));
    println!("= {}", f13(18446744073709551614, 7));
    println!("= {}", f13(9223372036854775807, -1073741824));
    println!("= {}", f14(108, 85070591730234615865843651857942052863, -1, 885149416, 18446744073709551614));
    println!("= {}", f15(2, -2, -10613391261, 7));
    println!("= {}", f16(2, 1302, 7, 268517630));
    println!("= {}", f16(99, 16383, 254, 1073741823));
    println!("= {}", f17(9223372036854775806, 2, 2, 2));
    println!("= {}", f17(99, 1, 9223372036854775806, 2147483647));
    println!("= {}", f18(5535771858, -2, 49, 2, 4294967294));
    println!("= {}", f18(1000, 2329229474066245933, 127, 4294967295, 4294967295));
    println!("= {}", f19(i8::MIN, 1000, 1));
    println!("= {}", f19(1, 1, 7));
    println!("= {}", f19(2, 99, 0));
    println!("= {}", f20(-1, 99, 18446744073709551615, -14));
    println!("= {}", f20(-5, 2, 18446744073709551615, 7));
    println!("= {}", f20(7, 2, 2, -4611686018427387904));
    println!("= {}", f21(1000, 7, 18446744073709551614, 7));
    println!("= {}", f21(2, 7, 7, 0));
    println!("= {}", f22(2147483647, 4294967295, 7, 99));
    println!("= {}", f22(0, 0, -5, 1));
    println!("= {}", f22(2147483647, 2147483647, 0, 7));
    println!("= {}", f23(9223372036854775807, 99, 4));
    println!("= {}", f24(40, 7, 1));
    println!("= {}", f25(0, 2, 0));
    println!("= {}", f25(2781393253855496535, 1, 9223372036854775806));
    println!("= {}", f26(99, -16384, 99));
    println!("= {}", f27(2147483647, 0, 18446744073709551615, 12, 2147483647));
    println!("= {}", f27(99, 0, 0, 7, 0));
    println!("= {}", f27(0, 2147483647, 18446744073709551615, 0, 99));
    println!("= {}", f28(7, 99, 1, 255));
    println!("= {}", f29(2147483647, 165541762457, 32767));
    println!("= {}", f29(0, 2, 65534));
}
