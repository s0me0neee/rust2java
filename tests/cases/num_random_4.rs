// Generated: random integer expressions over every type, none of which overflow.
#![allow(warnings, arithmetic_overflow, unconditional_panic)]
#![cfg_attr(rustfmt, rustfmt_skip)]
struct Pair<A, B> { a: A, b: B }
fn big_of<T: PartialOrd>(a: T, b: T) -> T { if a >= b { a } else { b } }
fn f0(p0: u32, p1: i8, p2: isize, p3: u8) -> usize {
    let h0 = (((0 as u16) & (256 as u16)) as u64) as usize;
    let x0 = (h0 % 3) + ((h0 ^ 3) % 3);
    let x1: usize = ((if 2u64 > (16777619 as u64) { x0 } else { x0 }) - (((1u64 as usize) >> 3) & 255)) * (((p0 <= p0) as usize) & (x0 * x0));
    let l2: Vec<i8> = vec![p1, (p0 as i8)];
    let x2 = l2.iter().filter(|&&x| x > p1 % p1).count();
    println!("f0: {} {:?} {:04}", x0, x1, x2);
    x2
}
fn f1(p0: i32, p1: u64, p2: isize, p3: u16) -> usize {
    let x0 = ((p3 as u64) as u64);
    let o1: Option<u64> = Some(p1.overflowing_sub(p1).0.wrapping_shl(15)); let x1 = o1.unwrap_or(0);
    let mut x2: u16 = (if 1000003u32 < 7u32 { p3 } else { p3 }); for i in 1..=2 { x2 = x2.wrapping_mul((31 as u16)).wrapping_add(i as u16); x2 ^= x2 >> 3; }
    let h4 = ((1000003u128 as u64) >> ((10 as u32) & 3)) as usize;
    let x4 = (h4 & 255) + ((h4 + 0) as u64 as usize & 255);
    println!("f1: {:X} {} {} {:04}", x0, x1, x2, x4);
    x4
}
fn f2(p0: isize, p1: u16) -> usize {
    let s0 = Pair { a: (65536i32 & 65535i32) + (7 as i32).saturating_pow(4), b: (3u64 + 1000003u64) * (((1009 as i64) >= 200i64) as u64) }; let x0 = s0.a;
    let q1 = (4294967295u64 - 0u64) <= (4294967295u64 + 2u64);
    let x2: i16 = ((200u8.count_zeros() as u64) as i16);
    let o3: Option<i64> = Some(7i64.checked_sub(128i64).unwrap_or(3i64) | (31000000217i64 + 100i64)); let x3 = o3.unwrap_or(0);
    let x4: usize = (((1099511627776u64 < 100u64) as u64) as usize) & 3;
    println!("f2: {} {} {} {} {} {}", x0, x2, x3, x4, s0.b, q1);
    x4
}
fn f3(p0: i16, p1: u128, p2: i64, p3: u8) -> u32 {
    let x0 = (3u128.clamp(1, 20) as isize) - 2isize;
    let x1: i128 = [p3.saturating_mul(p3), 2u8 - (1 as u8), ((1 as usize) as u8)].iter().map(|&x| x as i128).sum();
    let x2: i8 = (((2147483648i128 > x1) as u8) as i8) - ((127i8 / 100i8) * 31i8);
    let mut s3 = Pair { a: 31i32, b: 0u8 }; s3.a *= (31usize as i32); s3.b += 1; let x3 = s3.a;
    let x4 = (127u32 ^ 256u32).count_ones();
    println!("f3: {} {} {:X} {} {:>6}", x0, x1, x2, x3, x4);
    x4
}
fn f4(p0: u32, p1: i128, p2: usize, p3: isize) -> i16 {
    let l0: Vec<u128> = vec![1099511627776u128 + 1u128, (65536u64.count_ones() as u128)];
    let x0 = *l0.iter().max().unwrap();
    let l1: Vec<u32> = vec![p0, (p1 as u32)];
    let x1 = l1[((p0 as u64) % 2) as usize];
    let x2 = (200i64.leading_zeros() as u64).saturating_pow(3) * 16777619u64;
    let x3 = ((7i8 > 3i8) as isize) % ((127u8 as i64) as isize);
    let x4 = big_of(!1009i16, 3i16.checked_div(31i16).unwrap_or(0i16));
    println!("f4: {} {} {} {:?} {}", x0, x1, x2, x3, x4);
    x4
}
fn f5(p0: isize, p1: u64) -> i64 {
    let x0 = ((1000 as u128).min(0u128) * ((1i64 >= 1000i64) as u128)).saturating_add(7u128);
    let h1 = ((3u8 >= 3u8) as u64) as usize;
    let x1 = ((h1 + 0) as u64 as usize & 1) + (h1 / 1000 % 2);
    let mut x2: isize = (0u8 as isize) / (p1 as isize);
    x2 -= (127 as isize);
    x2 ^= p0 - p0;
    x2 += (x1 as isize);
    let x3: usize = 100usize >> (((x1 <= x1) as u32) & 3);
    let x4 = (((4294967295u32 / (65536 as u32)) as u64) as u64);
    let x5 = ((2147483648i128 as i32).count_ones() as i64) ^ (((7 as i64) / 3i64) ^ (p1 as i64));
    let x6: i64 = (((x1 + x1) != (x1 ^ 100usize)) as i64);
    println!("f5: {:08b} {} {} {:04} {} {:X} {}", x0, x1, x2, x3, x4, x5, x6);
    x6
}
fn f6(p0: i16, p1: u16) -> usize {
    let mut x0: usize = (if (16777619 as i128) == 4294967295i128 { 2usize * 7usize } else { 100usize.wrapping_pow(2) });
    x0 >>= 16;
    x0 |= (31 as usize);
    x0 |= 1000usize >> 11;
    const C1: usize = 65536usize; let x1 = (((200u64 as usize) >> 33) & 1023) ^ C1;
    let h2 = (31000000217u64.abs_diff((16777619 as u64)) % (1000u32.count_zeros() as u64)) as usize;
    let x2 = (h2 & 255) + ((h2 >> 26) & 255);
    let mut n3 = x2.pow(2); let mut x3: usize = 0; while n3 > 0 { x3 ^= n3 % 10; n3 /= 10; }
    println!("f6: {} {} {:?} {}", x0, x1, x2, x3);
    x3
}
fn f7(p0: i128, p1: usize) -> usize {
    let h0 = 31000000217u64 as usize;
    let x0 = ((h0 >> 56) & 7) + (h0 % 7);
    let mut x1 = 7i64; for i in 0..5i32 { x1 = (x1 * (i as i64)) ^ 128i64; }
    let mut x2 = ((1009i32.leading_zeros() as usize) as u128);
    x2 |= ((x0 > x0) as u128);
    let q3 = ((200u64 < 100u64) as i64) != x1;
    let l4: Vec<u32> = vec![65535u32.checked_sub(31u32).unwrap_or(4294967295u32), 7u32.pow(2)];
    let x4 = l4.iter().filter(|&&x| x > 5u32.saturating_pow(2)).count();
    println!("f7: {:>6} {} {:#x} {} {}", x0, x1, x2, x4, q3);
    x4
}
fn f8(p0: u16, p1: i32, p2: u8) -> i32 {
    let mut x0: u64 = (1000003u128.count_ones() as u64); for i in 1..=3 { x0 = x0.wrapping_mul(1000003u64).wrapping_add(i as u64); x0 ^= x0 >> 3; }
    let l1: Vec<u128> = vec![(if 1009usize >= (10 as usize) { 200u128 } else { 65536u128 }), (if 2usize == 1000003usize { 127u128 } else { 10u128 }), (if 200u32 == (1000 as u32) { 1u128 } else { 2147483648u128 })];
    let x1 = l1.iter().fold(0u128, |a, b| a.wrapping_add(*b));
    let x2: i8 = (((31 as i8) | 2i8) >> 2) + (((3 as i8) >> 6) & (1i8 + 1i8));
    let x3: i32 = match ((1009usize != 100usize) as i64) { 1 => (1i64 as i32), 2..=50 => p1.checked_sub(p1).unwrap_or(p1), _ => 5i32 };
    println!("f8: {} {:X} {:#x} {:x}", x0, x1, x2, x3);
    x3
}
fn f9(p0: u16, p1: i64, p2: usize, p3: i128) -> u16 {
    let x0 = (if 1000003u32 <= 200u32 { p1 } else { 1000003i64 }).swap_bytes() / (p1 << 14);
    let l1: Vec<i64> = vec![p1 * 3i64, p1.clamp(1, 20), p1 | 16777619i64];
    let x1 = l1.iter().filter(|&&x| x > x0).count();
    let mut x2: u16 = p0.min(p0); for i in 1..=4 { x2 = x2.wrapping_mul(200u16).wrapping_add(i as u16); x2 ^= x2 >> 3; }
    println!("f9: {:04} {} {}", x0, x1, x2);
    x2
}
fn f10(p0: u8, p1: u32, p2: i16, p3: i8) -> usize {
    let l0: Vec<u64> = vec![((31i128 != 65535i128) as u64), 65535u64 >> (p1 & 7), 1000u64 % 3u64];
    let x0 = l0.iter().filter(|&&x| x > 31u64 >> (1009i32 & 3)).count();
    let mut x1: i16 = (if p1 < p1 { p2 } else { p2 }) - (p2 | (7 as i16));
    x1 -= (1009 as i16) % 127i16;
    x1 <<= 12;
    x1 *= (x0 as i16);
    let h2 = (p3.checked_div(p3).unwrap_or(2i8).count_ones() as u64) as usize;
    let x2 = (h2 % 3) + (h2 & 255);
    println!("f10: {} {:b} {}", x0, x1, x2);
    x2
}
fn f11(p0: u16, p1: isize) -> i64 {
    let l0: Vec<isize> = vec![255isize & p1, p1 / p1];
    let mut s0 = l0.clone(); s0.sort(); let x0 = s0[1];
    let x1 = 31i32;
    let x2 = (if ((1 as usize) as u8) < 128u8.abs_diff(31u8) { (p0 * p0).max(p0 + p0) } else { (16777619usize as u16) | (5usize as u16) });
    let mut x3: i128 = (100i128 * 1099511627776i128) << 8;
    x3 -= 0i128 * 1000003i128;
    x3 |= 200i128.overflowing_add(1000003i128).0;
    let x4: i64 = (((256 as u64) / 65536u64) as i64) ^ (200u8.count_zeros() as i64);
    println!("f11: {} {} {} {:x} {}", x0, x1, x2, x3, x4);
    x4
}
fn f12(p0: i128, p1: u8) -> u32 {
    let h0 = 200u64 as usize;
    let x0 = ((h0 >> 59) & 7) + ((h0 ^ 10) % 10);
    let x1 = (100isize as usize);
    let x2 = ((if p0 > 200i128 { (1 as u64) + 1000003u64 } else { 16777619u64.overflowing_sub(1099511627776u64).0 }) as u8);
    let mut x3 = ((p0.trailing_zeros() as isize) as u32);
    x3 /= 65535u32 - 100u32;
    x3 |= (x2 as u32);
    x3 >>= 10;
    println!("f12: {} {} {} {:04}", x0, x1, x2, x3);
    x3
}
fn f13(p0: u32, p1: i64) -> usize {
    let x0: u64 = ((if 5u128 >= 256u128 { 65536u64 } else { 10u64 }) << 20).rotate_right(45);
    let x1: u128 = (if p0.wrapping_mul(p0) == (p1 as u32) { ((p1 as i32) as u128) } else { (100u128 ^ 7u128).checked_sub(31000000217u128).unwrap_or(10u128) });
    let x2: i32 = (if (5 as i32).wrapping_neg() <= (x1 as i32) { (255i32 as i32).checked_mul(1000003i32).unwrap_or(65536i32) } else { (255i32 as i32) - (128i32 * 1000i32) });
    let x3: i32 = (if 65535isize < (1009 as isize) { x2.saturating_sub(127i32) } else { x2 }).checked_sub((p1 as i32).overflowing_mul(x2 | (31 as i32)).0).unwrap_or(x2);
    let x4: usize = (if (127u16 ^ 5u16) >= 31u16.wrapping_pow(2) { (((x0 & x0) as usize) ^ (((x0 & x0) as usize) >> 57)) & 1023 } else { (if 5u8 > 5u8 { 65535usize } else { (200 as usize) + (10 as usize) }) });
    let x5 = x4;
    let x6 = (if 10u128 >= 10u128 { 1usize >> 19 } else { x4 + x5 }) * (x5 * 1000usize).clamp(100, 120);
    println!("f13: {} {:?} {:04} {:#x} {} {} {}", x0, x1, x2, x3, x4, x5, x6);
    x6
}
fn f14(p0: u128, p1: i32) -> u128 {
    let s0 = Pair { a: ((31u64 as u8).trailing_zeros() as i128), b: 1i16 }; let x0 = s0.a;
    let o1: Option<usize> = Some((if 128u16 >= 256u16 { 10usize } else { 2usize }) | (1usize ^ (10 as usize))); let x1 = o1.unwrap_or(0);
    let x3 = (if 5u64 == 255u64 { ((14695981039346656037u64 as usize) ^ ((14695981039346656037u64 as usize) >> 43)) & 1 } else { x1 * x1 }).rem_euclid((x1 | 255usize).overflowing_add(x1).0);
    let l4: Vec<u32> = vec![16777619u32.saturating_add(16777619u32), (127 as u32).max(128u32), (if p1 <= p1 { 256u32 } else { 255u32 }), 255u32.swap_bytes()];
    let x4 = l4.iter().filter(|&&x| x > (if (127 as u32) >= 31u32 { 1u32 } else { (1 as u32) })).count();
    let o5: Option<usize> = Some((100u64 as usize) & 15); let x5 = o5.unwrap_or(0);
    let x6: u128 = ((!p0) + (100u16 as u128)).saturating_pow(4);
    println!("f14: {:>6} {:?} {} {} {:>6} {:>6} {}", x0, x1, x3, x4, x5, x6, s0.b);
    x6
}
fn f15(p0: u64, p1: u64, p2: i32, p3: u8) -> usize {
    let x0: isize = (128u128 as isize).signum().pow(0);
    let l1: Vec<u8> = vec![((p3 != p3) as u8), p3, p3.wrapping_add(p3), p3 | p3];
    let x1 = l1.iter().filter(|&&x| x > (p3 as u8)).count();
    let x2 = 3i8.abs().reverse_bits() % 1i8.abs().wrapping_add((p3 as i8));
    let (t3, x3): (i8, usize) = (x2.saturating_pow(3).reverse_bits(), x1.saturating_add(16777619usize) * (x1 - x1));
    let h4 = ((65535u16 | 1009u16) as u64) as usize;
    let x4 = ((h4 ^ 3) % 3) + ((h4 >> 7) & 1);
    println!("f15: {} {} {} {} {} {:?}", x0, x1, x2, x3, x4, t3);
    x4
}
fn f16(p0: i8, p1: u32, p2: u8, p3: u16, p4: u8) -> i32 {
    let x0 = (1000003 as u64).saturating_pow(1).div_euclid((5u64 as u64) + (if 65536i128 < (16777619 as i128) { 16777619u64 } else { 1099511627776u64 }));
    const C1: u16 = 0u16; let x1 = (x0 as u16) ^ C1;
    let x2 = 100i8.saturating_mul((p4 as i8)).saturating_add((0i8 | p0) << ((255 as u32) & 3));
    let h3 = (255i32.leading_zeros() as u64).checked_mul(x0.checked_mul(x0).unwrap_or(x0)).unwrap_or(x0) as usize;
    let x3 = (h3 & 7) + ((h3 >> 36) & 7);
    let mut x4: i64 = (2i64 * (31 as i64)).checked_sub(1000003i64 | (16777619 as i64)).unwrap_or((256 as i64));
    x4 |= (127 as i64) - 1i64;
    x4 -= (7 as i64).signum();
    let l5: Vec<i32> = vec![(x4 as i32), 1000i32 ^ 200i32, 1000i32, 1000i32 ^ 65536i32];
    let x5 = l5.iter().fold(0i32, |a, b| a.wrapping_add(*b));
    let q6 = (p1 / p1) < p1.checked_sub(p1).unwrap_or(p1);
    println!("f16: {:b} {:?} {:X} {} {} {} {}", x0, x1, x2, x3, x4, x5, q6);
    x5
}
fn f17(p0: usize, p1: u32, p2: u8, p3: u64) -> i32 {
    let x0 = (p2 as u32).rotate_left(15) ^ (((31 as i32) != 1000003i32) as u32);
    let l1: Vec<u8> = vec![(14695981039346656037u64 as u8), p2 >> 7, ((1009i16 <= 1000i16) as u8), (31i16 as u8)];
    let x1 = *l1.iter().min().unwrap();
    let mut x2 = (((2u16 == 3u16) as u16) as i64);
    x2 += 1i64.wrapping_add((1009 as i64));
    let x3: i32 = (((if x2 <= x2 { 4294967295u128 } else { 7u128 }) & (4294967295u128 ^ 2u128)).leading_zeros() as i32);
    println!("f17: {:b} {:?} {:>6} {}", x0, x1, x2, x3);
    x3
}
fn f18(p0: u8, p1: u16, p2: u32, p3: i64, p4: usize) -> usize {
    let x0: i64 = p3;
    let q1 = (256i16 * 0i16) <= (3 as i16).signum();
    let x2 = ((p4 * p4.clamp(100, 120)) as i32);
    let x3 = ((x2 as u8) as u128);
    let x4 = p0.wrapping_mul(p0).overflowing_mul((p0 as u8)).0.overflowing_sub(p0).0;
    let x5: u16 = ((p0 as u16) & (p1 | 256u16)) + (p1.swap_bytes() + 7u16);
    let l6: Vec<usize> = vec![p4 - p4, ((1 as i8).leading_zeros() as usize)];
    let x6 = *l6.iter().min().unwrap();
    println!("f18: {} {:#x} {:x} {:>6} {:?} {} {}", x0, x2, x3, x4, x5, x6, q1);
    x6
}
fn f19(p0: u128, p1: u8, p2: usize, p3: i128) -> i8 {
    let mut x0 = (p2 << (10i32 & 3)) | p2;
    x0 += p2 + p2;
    let x1: i64 = (if 2u32 < 255u32 { 7i64 } else { 16777619i64 }).overflowing_add(256i64.saturating_mul(200i64)).0 + ((p0 * 1000003u128) as i64);
    let x2: i32 = (100 as i32).overflowing_sub((16777619u32 as i32)).0 % ((100u16 as i32) << 28);
    let x3 = ((2u32 != 4294967295u32.wrapping_add(128u32)) as u128);
    let mut m4: std::collections::BTreeMap<isize, isize> = std::collections::BTreeMap::new(); m4.insert(1009isize - 10isize, 10isize & (7 as isize)); *m4.entry(10isize & (7 as isize)).or_insert((16777619 as isize)) ^= 1; let x4 = *m4.values().max().unwrap();
    let s5 = Pair { a: (if 1u16 >= 127u16 { 0i8 } else { 10i8 }) - (100i8 / 100i8), b: 5i8.saturating_pow(1).saturating_mul(127i8.checked_sub(1i8).unwrap_or(5i8)) }; let x5 = s5.a;
    println!("f19: {} {} {:X} {:x} {} {:08b} {}", x0, x1, x2, x3, x4, x5, s5.b);
    x5
}
fn f20(p0: i32, p1: i64) -> i128 {
    let x0 = (p1.rem_euclid(p1) | (p1 - p1)).saturating_pow(1);
    let q1 = 1i16.wrapping_mul((31 as i16)) > 1000i16.checked_add((1 as i16)).unwrap_or((200 as i16));
    let x2: u8 = ((2 as u8) | (7u8 + 0u8)) + 7u8.wrapping_pow(0).abs_diff((127u32 as u8));
    let s3 = Pair { a: (p1.leading_zeros() as u16) >> 1, b: (255u64 * (1 as u64)) | ((16777619 as u64) - 200u64) }; let x3 = s3.a;
    let mut x4 = (200i16 + 128i16) | ((x2 > x2) as i16);
    x4 += (1i64 as i16);
    x4 /= (31 as i16) + 255i16;
    let x5 = (1009isize % ((x4 == x4) as isize)) | (((x3 < x3) as i8).trailing_zeros() as isize);
    let mut x6 = ((((1 as u64) > 65536u64) as i16) as i128);
    x6 >>= 7;
    println!("f20: {} {} {} {:#x} {} {} {} {}", x0, x2, x3, x4, x5, x6, q1, s3.b);
    x6
}
fn f21(p0: u128, p1: u32) -> usize {
    const C0: i8 = (3 as i8); let x0 = (5i8 & 127i8) ^ C0;
    let x1 = ((100 as i16) % 7i16).overflowing_sub((3 as i16).clamp(0, 1)).0 & (((31 as isize) as i16) | ((10i128 < 255i128) as i16));
    let (t2, x2): (i32, i32) = (((1099511627776i64 >= 3i64) as i32), (if 5i16 > x1 { 255i32 } else { 1i32 }) >> 17);
    let h3 = ((1099511627776u64 + 16777619u64) | (3u64 >> 26)) as usize;
    let x3 = ((h3 + 0) as u64 as usize & 255) + ((h3 ^ 3) % 3);
    let l4: Vec<i128> = vec![((65536 as usize) as i128), (2147483648u64 as i128), !2i128, 1000i128];
    let x4 = l4.iter().filter(|&&x| x > 3i128.min(2147483648i128)).count();
    println!("f21: {:08b} {} {:x} {:04} {} {}", x0, x1, x2, x3, x4, t2);
    x4
}
fn f22(p0: usize, p1: i64, p2: i32) -> i128 {
    let x0 = ((p2 as isize).checked_div(128isize.clamp(1, 20)).unwrap_or(65535isize) as u64);
    let x1 = (if 3u8 == 7u8 { 31u8 % 31u8 } else { (((3 as u16) >= 31u16) as u8) }) / (1000003isize as u8).wrapping_sub((31 as u8) + 0u8);
    let x2: i128 = ((1i128 * 31i128) >> (p2 & 15)) + (5 as i128);
    println!("f22: {:b} {:>6} {}", x0, x1, x2);
    x2
}
fn f23(p0: u32, p1: u64, p2: i32, p3: i64, p4: u8) -> usize {
    let x0: i16 = ((1u32 as i16) + (256i16 * 31i16)) % (1i16.overflowing_mul(1i16).0 ^ (p2.leading_zeros() as i16));
    let x1 = 127u64;
    let x2 = (if (p0 / 31u32) == (p0 - p0) { (if p0 >= 127u32 { (100usize as u64) } else { p1.reverse_bits() }) } else { (p1 / p1).min((if 1099511627776i128 < 1i128 { p1 } else { p1 })) });
    let x3 = 200u8;
    let mut x4 = p4.wrapping_shl(7) + (127u16 as u8);
    x4 &= (p0 as u8);
    x4 %= ((1 as i8) as u8);
    let q5 = ((255u128 >= 100u128) as isize) != (5u16 as isize);
    let h6 = ((p2 as i8) as u64) as usize;
    let x6 = ((h6 ^ 10) % 10) + (h6 / 10 % 2);
    println!("f23: {} {:#x} {} {} {:b} {} {}", x0, x1, x2, x3, x4, x6, q5);
    x6
}
fn f24(p0: i32, p1: u16, p2: u32) -> i32 {
    let x0 = ((16777619 as u64).wrapping_mul((1009 as u64)) as i16).max((((p0 != p0) as i16) as i16));
    let o1: Option<i32> = Some((if 31u16 > p1 { p0 } else { (1u8 as i32) })); let x1 = o1.unwrap_or(0);
    let q2 = (p0 - p0) == (16777619i64.trailing_zeros() as i32);
    println!("f24: {} {} {}", x0, x1, q2);
    x1
}
fn f25(p0: i128, p1: i64, p2: u8, p3: i16) -> isize {
    let l0: Vec<i8> = vec![1i8.overflowing_add(100i8).0, 5i8 << 7, (p1 as i8), (p3.count_ones() as i8)];
    let mut s0 = l0.clone(); s0.sort(); let x0 = s0[2];
    let x1 = ((if 200isize <= 255isize { (127 as isize) } else { 256isize }) as u32) + 255u32.wrapping_mul(127u32).wrapping_shl(27);
    let x2 = ((x1 == x1) as isize) | ((p2 >> 5).trailing_zeros() as isize);
    println!("f25: {:?} {} {:>6}", x0, x1, x2);
    x2
}
fn f26(p0: u64, p1: u128, p2: u8) -> usize {
    let l0: Vec<u8> = vec![(p2 as u8), (if 65536isize >= 1000isize { p2 } else { 100u8 })];
    let x0 = l0.iter().fold(0u8, |a, b| a.wrapping_add(*b));
    let q1 = p2.checked_div(x0).unwrap_or(p2) <= (100i8 as u8);
    let h2 = ((0u32 + 10u32).trailing_zeros() as u64) as usize;
    let x2 = ((h2 + 0) as u64 as usize & 1) + ((h2 >> 53) & 1);
    println!("f26: {} {:>6} {}", x0, x2, q1);
    x2
}
fn f27(p0: i32, p1: u32, p2: i8, p3: u128, p4: i32) -> i32 {
    let x0: i64 = ((65536isize as u8).max((if (2 as u8) >= 200u8 { (128 as u8) } else { 3u8 })).trailing_zeros() as i64);
    let x1 = (x0 as i128);
    let x2: u8 = (p1.max((x0 as u32)) as u8);
    let x3 = ((x2 | x2) + (x1 as u8)) >> (p1 & 7);
    let x4 = ((16777619isize * 65535isize) + ((0 as isize) - (31 as isize))) + (x0 as isize).checked_mul(7isize & 1009isize).unwrap_or(16777619isize);
    let mut x5 = p4.checked_mul(p0).unwrap_or(p4).checked_sub(p4.clamp(1, 120)).unwrap_or(p4);
    x5 /= (p4 as i32);
    println!("f27: {:#x} {} {} {} {} {:#x}", x0, x1, x2, x3, x4, x5);
    x5
}
fn f28(p0: u128, p1: u32, p2: i8) -> u32 {
    let s0 = Pair { a: (((2 as usize) * (128 as usize)) as u128), b: (255i32 + 1000003i32) << 9 }; let x0 = s0.a;
    let x1 = (p1.pow(2) * p1.saturating_add(p1)) * (((2i128 <= (256 as i128)) as u32) as u32);
    let q2 = (p0 * 127u128) > (if 65536i32 < 0i32 { p0 } else { x0 });
    println!("f28: {} {} {:x} {}", x0, x1, s0.b, q2);
    x1
}
fn f29(p0: usize, p1: i128, p2: u32) -> u64 {
    let h0 = 2147483648u64 as usize;
    let x0 = (h0 / 1000 % 256) + ((h0 + 0) as u64 as usize & 255);
    let x1 = ((x0 as u32) << 27).abs_diff((p2 - p2) % p2);
    let mut x2 = ((x1 != p2) as u32).saturating_mul(p2);
    x2 >>= 9;
    let s3 = Pair { a: ((7u8 != 100u8) as i64), b: ((7i64 <= 1000i64) as i16) ^ 1009i16 }; let x3 = s3.a;
    let x4: i8 = match 31u8 / 7u8 { 10 => 0i8 + (5 as i8), 11..=50 => 3i8.div_euclid(1i8), _ => 7i8 / (127 as i8) };
    let x6 = 1000003u64 >> (127i32.leading_zeros() & 7);
    println!("f29: {} {} {:X} {:#x} {} {} {:b}", x0, x1, x2, x3, x4, x6, s3.b);
    x6
}
fn main() {
    println!("= {}", f0(2, 127, 2, 18));
    println!("= {}", f0(4294967295, 127, -5237539483, 7));
    println!("= {}", f0(4294967295, i8::MIN, 1000, 99));
    println!("= {}", f1(-8, 99, 1000, 0));
    println!("= {}", f1(-1311535767, 449378264, 1, 65535));
    println!("= {}", f1(2147483647, 18446744073709551614, -8784116788, 32767));
    println!("= {}", f2(0, 7));
    println!("= {}", f3(-2, 0, -1, 127));
    println!("= {}", f3(32767, 340282366920938463463374607431768211454, 9223372036854775806, 99));
    println!("= {}", f3(-1, 1, -2, 254));
    println!("= {}", f4(1, 0, 573141960, 1000));
    println!("= {}", f4(1064951608, 0, 0, 2));
    println!("= {}", f4(2, -8, 740116395160, -4499992706));
    println!("= {}", f5(4510075645, 2));
    println!("= {}", f6(i16::MIN, 7));
    println!("= {}", f6(32767, 0));
    println!("= {}", f6(7, 1));
    println!("= {}", f7(-141626671139, 0));
    println!("= {}", f8(2, i32::MIN, 99));
    println!("= {}", f9(32767, 7, 4, 245));
    println!("= {}", f10(254, 1, 20789, -15));
    println!("= {}", f11(2, 99));
    println!("= {}", f12(0, 99));
    println!("= {}", f12(201, 0));
    println!("= {}", f13(1, 0));
    println!("= {}", f13(99, 1));
    println!("= {}", f13(2, 7));
    println!("= {}", f14(170141183460469231731687303715884105727, 2147483646));
    println!("= {}", f15(0, 18446744073709551615, 0, 1));
    println!("= {}", f16(63, 7, 150, 0, 99));
    println!("= {}", f16(91, 4294967295, 82, 0, 2));
    println!("= {}", f17(0, 7, 0, 0));
    println!("= {}", f17(1000, 99, 99, 1));
    println!("= {}", f18(7, 99, 2147483647, 9223372036854775806, 0));
    println!("= {}", f18(0, 65534, 1, 1, 1000));
    println!("= {}", f18(2, 65534, 99, 9223372036854775807, 1000));
    println!("= {}", f19(7, 254, 1, 170141183460469231731687303715884105727));
    println!("= {}", f19(0, 1, 0, 170141183460469231731687303715884105726));
    println!("= {}", f19(0, 1, 1000, i128::MIN));
    println!("= {}", f20(-1073741824, 4611686018427387903));
    println!("= {}", f20(2, -2));
    println!("= {}", f20(-2, 7));
    println!("= {}", f21(1, 4294967295));
    println!("= {}", f22(1000, i64::MIN, 2));
    println!("= {}", f22(251449036351, 4611686018427387903, -45895));
    println!("= {}", f23(4294967294, 9223372036854775807, -33691, 1, 127));
    println!("= {}", f23(2147483647, 7, 2, 99, 7));
    println!("= {}", f23(99, 2, -1073741824, 4611686018427387903, 0));
    println!("= {}", f24(-1073741824, 32767, 4294967295));
    println!("= {}", f24(99, 1, 211587133));
    println!("= {}", f25(0, 9223372036854775806, 90, 99));
    println!("= {}", f25(1, 9223372036854775807, 99, 0));
    println!("= {}", f25(-1, 149, 255, i16::MIN));
    println!("= {}", f26(99, 170141183460469231731687303715884105727, 99));
    println!("= {}", f27(1073741823, 249, -1, 99, i32::MIN));
    println!("= {}", f27(2, 4294967295, 0, 7, 1));
    println!("= {}", f28(2, 7, -64));
    println!("= {}", f29(2, 7, 99));
    println!("= {}", f29(1, 170141183460469231731687303715884105727, 4294967295));
}
