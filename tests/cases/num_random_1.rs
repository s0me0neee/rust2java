// Generated: random integer expressions over every type, none of which overflow.
#![allow(warnings, arithmetic_overflow, unconditional_panic)]
#![cfg_attr(rustfmt, rustfmt_skip)]
struct Pair<A, B> { a: A, b: B }
fn big_of<T: PartialOrd>(a: T, b: T) -> T { if a >= b { a } else { b } }
fn f0(p0: isize, p1: u64, p2: i128, p3: u32) -> i64 {
    let l0: Vec<u64> = vec![p1, (p3 as u64), p1.abs_diff(p1)];
    let mut s0 = l0.clone(); s0.sort(); let x0 = s0[1];
    let l1: Vec<i32> = vec![(x0.leading_zeros() as i32), ((5 as i64) as i32)];
    let mut s1 = l1.clone(); s1.sort(); let x1 = s1[1];
    let mut x3: i64 = (p2 as i64); for i in 1..=5 { x3 = x3.wrapping_mul((0 as i64)).wrapping_add(i as i64); x3 ^= x3 >> 3; }
    println!("f0: {} {:08b} {}", x0, x1, x3);
    x3
}
fn f1(p0: u8, p1: usize, p2: i128) -> i8 {
    let x0 = (((1009 as i16) as i16).rem_euclid((5 as i16)).leading_zeros() as u8);
    let x1 = 7isize.div_euclid(5isize + 2isize) / 1009isize;
    let x2 = (p1 as i128);
    let q4 = (31000000217i64 / 65535i64) >= (if 16777619u32 >= 200u32 { (1000003 as i64) } else { (255 as i64) });
    let x5 = (3i8.pow(0) - 31i8) ^ 3i8;
    println!("f1: {} {} {} {:04} {}", x0, x1, x2, x5, q4);
    x5
}
fn f2(p0: u8, p1: u16, p2: i16, p3: u64) -> usize {
    let x0: usize = ((1000003usize - 256usize) % 1009usize) & ((if (10 as u32) <= 5u32 { 1000isize } else { 0isize }) as usize);
    let x1: i64 = ((0i8 as i64) % (100i64 + (0 as i64))).pow(2);
    let mut x2 = (3usize - x0) | x0.abs_diff(x0);
    x2 *= ((10i64 <= 127i64) as usize);
    let l3: Vec<u64> = vec![p3, (x0 as u64), (if 255i32 != 1000003i32 { p3 } else { p3 })];
    let x3 = l3.iter().filter(|&&x| x > (7i32 as u64)).count();
    let x4 = ((x2 << 1) % (1009i32 as usize)) / ((p3.overflowing_mul(p3).0 as usize) & 255);
    println!("f2: {:?} {:>6} {:?} {} {}", x0, x1, x2, x3, x4);
    x4
}
fn f3(p0: i32, p1: u32) -> usize {
    let mut x0 = ((7u64 as i16) as i32);
    x0 |= p0 - p0;
    x0 /= 256i32;
    let h1 = (127u8.min((127 as u8)) as u64) as usize;
    let x1 = ((h1 ^ 7) % 7) + (h1 % 7);
    let mut n2 = (128i128 as usize); let mut x2: usize = 0; while n2 > 0 { x2 ^= n2 % 10; n2 /= 10; }
    let l3: Vec<i16> = vec![10i16.reverse_bits(), (0 as i16).overflowing_mul((5 as i16)).0];
    let x3 = l3.iter().filter(|&&x| x > ((128 as i16) as i16)).count();
    println!("f3: {:#x} {} {} {:04}", x0, x1, x2, x3);
    x3
}
fn f4(p0: u64, p1: i64, p2: usize, p3: i128, p4: i16) -> usize {
    let x0 = p3 ^ (!p3);
    let q1 = x0 != (p4 as i128);
    let o2: Option<usize> = Some(p2 << 15); let x2 = o2.unwrap_or(0);
    let x3 = ((0isize >= 256isize) as u128).wrapping_add((if 3u16 == 31u16 { (31 as u128) & 1099511627776u128 } else { 65536u128 }));
    let l4: Vec<u8> = vec![(128 as u8) - 0u8, (((128 as u8) != 1u8) as u8), !255u8, (0u32.count_zeros() as u8)];
    let x4 = l4.iter().filter(|&&x| x > 0u8 << (65535u32 & 7)).count();
    println!("f4: {} {} {} {} {}", x0, x2, x3, x4, q1);
    x4
}
fn f5(p0: i64, p1: u16, p2: u8) -> usize {
    let x0: usize = ((100u32 as u32).trailing_zeros() as usize).rem_euclid((if 1isize < 256isize { (10 as usize) } else { 127usize - (0 as usize) }));
    let h1 = ((31i32 != 31i32) as u64).wrapping_sub((65535i32 as u64)) as usize;
    let x1 = (h1 % 1000) + ((h1 + 0) as u64 as usize & 7);
    let h2 = (if 31i32 >= 0i32 { !1099511627776u64 } else { (p0.leading_zeros() as u64) }) as usize;
    let x2 = (h2.count_ones() as usize) + ((h2 ^ 3) % 3);
    let x3 = (p2.saturating_sub(p2) as i128) * (if 127i32 < 31i32 { 65536i128.checked_div(200i128).unwrap_or(128i128) } else { 7i128 << 18 });
    let mut s4 = Pair { a: (255u128 as u16), b: 0u8 }; s4.a += ((31isize <= 3isize) as u16); s4.b += 1; let x4 = s4.a;
    let x5: usize = (((1000 as i16).checked_add(5i16).unwrap_or(1i16).trailing_zeros() as u16) as usize);
    println!("f5: {} {} {:04} {} {} {}", x0, x1, x2, x3, x4, x5);
    x5
}
fn f6(p0: u16, p1: u8, p2: usize, p3: i128, p4: u64) -> usize {
    let x0 = (0i16.checked_div(2i16).unwrap_or((1 as i16)).wrapping_shl(10).trailing_zeros() as usize);
    let x1: i32 = ((10i64.swap_bytes() << 0) as i32);
    let mut x2: u64 = ((p2 == (3 as usize)) as u64); for i in 1..=6 { x2 = x2.wrapping_mul(14695981039346656037u64).wrapping_add(i as u64); x2 ^= x2 >> 3; }
    let s3 = Pair { a: (p3.count_ones() as u128) / (10u128 % 2147483648u128), b: x1.wrapping_pow(0) - (10isize as i32) }; let x3 = s3.a;
    let l4: Vec<u32> = vec![(4294967295u64 as u32), 128u32 - 31u32, (x0 as u32)];
    let x4 = *l4.iter().max().unwrap();
    let (t5, x5): (isize, i128) = (((!p1).leading_zeros() as isize), (p3 % p3) + (p3.count_ones() as i128));
    let h6 = ((255u64 << (x4 & 3)) - (x3 as u64)) as usize;
    let x6 = ((h6 >> 19) & 255) + (h6 & 255);
    println!("f6: {} {} {} {:x} {} {} {} {:#x} {:?}", x0, x1, x2, x3, x4, x5, x6, s3.b, t5);
    x6
}
fn f7(p0: usize, p1: u8, p2: i32, p3: i8) -> i64 {
    let l0: Vec<u32> = vec![2u32 ^ 2u32, 5u32, 100u32];
    let x0 = *l0.iter().min().unwrap();
    let x1 = (127i128 + 4294967295i128.saturating_sub(65535i128)).div_euclid(((256 as i128) & 1009i128).saturating_sub((100 as i128)));
    let x2: u32 = x0;
    let q3 = (p0 * p0) < (127u32.count_zeros() as usize);
    let mut x4 = 3u16.abs_diff(1u16).overflowing_mul(7u16 & (127 as u16)).0;
    x4 *= (1099511627776i64.count_ones() as u16);
    let q5 = (128 as u128).min((2 as u128)) == (1009u128 << (x0 & 15));
    let (t6, x6): (u128, i64) = (31u128.abs_diff((31000000217u64 as u128)), (((100 as u128) as u64) as i64));
    println!("f7: {} {} {:?} {} {:>6} {} {} {:X}", x0, x1, x2, x4, x6, q3, q5, t6);
    x6
}
fn f8(p0: i64, p1: i32) -> i128 {
    let (t0, x0): (usize, u8) = ((if 1009u16 == 3u16 { (127u16 as usize) } else { (255u16.count_zeros() as usize) }), 127u8.overflowing_mul(100u8).0 + ((31 as u64) as u8));
    let (t1, x1): (usize, i16) = ((if 1099511627776i128 <= 65536i128 { 200usize * 1000003usize } else { (255u64.count_zeros() as usize) }), (127i16 >> (x0 & 15)).checked_sub(1000i16.signum()).unwrap_or(1i16));
    let x2 = (0isize.min(1isize - (7 as isize)) as i128);
    println!("f8: {:X} {:b} {:X} {:>6} {}", x0, x1, x2, t0, t1);
    x2
}
fn f9(p0: u64, p1: u32, p2: u64, p3: u32, p4: u64) -> u64 {
    let x0: usize = (if (p0 as u8) >= (0u8 + 7u8) { ((5i32 != 10i32) as usize) } else { (1009 as usize) });
    let q1 = (1 as u128).checked_add(2147483648u128).unwrap_or((256 as u128)) >= (0 as u128);
    let q2 = 10i16 >= 31i16;
    let mut x3: u32 = p1 << (p3 & 3); for i in 1..=5 { x3 = x3.wrapping_mul((200 as u32)).wrapping_add(i as u32); x3 ^= x3 >> 3; }
    let q4 = 0u8 < (p1 as u8);
    let l5: Vec<u64> = vec![p0, (2u16 as u64), p2.checked_sub(p4).unwrap_or(4294967295u64), p4];
    let x5 = l5.iter().fold(0u64, |a, b| a.wrapping_add(*b));
    println!("f9: {} {:08b} {} {} {} {}", x0, x3, x5, q1, q2, q4);
    x5
}
fn f10(p0: u32, p1: u128, p2: i32, p3: u64, p4: u32) -> u32 {
    let h0 = ((5 as u8).clamp(5, 100) as u64) as usize;
    let x0 = (h0 / 3 % 8) + (h0 & 7);
    let mut s1 = Pair { a: 2147483648i64 * 65536i64, b: 0u8 }; s1.a &= 16777619i64; s1.b += 1; let x1 = s1.a;
    let h2 = (10u64 | p3).checked_div(p3).unwrap_or((3 as u64)) as usize;
    let x2 = ((h2 >> 16) & 1) + (h2 / 1000 % 2);
    let (t3, x3): (u32, u32) = (((p3 ^ (2 as u64)) as u32), ((100 as u8).rem_euclid(3u8) as u32));
    let x4: i8 = ((0 as isize) as i8).wrapping_sub(2i8) * ((1i8 << 3) | (3i8 / (31 as i8)));
    let x5: u32 = p4.reverse_bits();
    let q6 = (((2 as i128) <= (65535 as i128)) as u32) <= ((p0 == p0) as u32);
    println!("f10: {} {} {:04} {:?} {} {:b} {:b} {}", x0, x1, x2, x3, x4, x5, t3, q6);
    x5
}
fn f11(p0: u64, p1: u32) -> usize {
    let l0: Vec<i64> = vec![((7 as i128) as i64), 1i64.wrapping_add(1009i64)];
    let (t1, x1): (u8, i16) = (((p1 == p1) as u8), (7u8 as i16));
    let q2 = p1 < p1.saturating_add(p1);
    let x4 = (if (127u16.trailing_zeros() as u128) <= (31000000217u128 * 100u128) { 255u8 | 1u8 } else { 7u8.overflowing_add(5u8).0 % (p0.leading_zeros() as u8) });
    let x5: usize = (((p0.count_zeros() as u128) % 127u128.checked_sub(100u128).unwrap_or(4294967295u128)).trailing_zeros() as usize);
    println!("f11: {} {:>6} {} {} {}", x1, x4, x5, t1, q2);
    x5
}
fn f12(p0: i16, p1: isize, p2: u128, p3: u64) -> usize {
    let x0: usize = (if (p3 as u8) > 255u8.clamp(20, 100) { (1 as usize) } else { (p3 as usize) & 255 });
    let q1 = (1009i128 << 24) < (65536i128 ^ 7i128);
    let h2 = (if 1000003i32 <= (65536 as i32) { 1000u64.saturating_add(p3) } else { (p3 as u64) }) as usize;
    let x2 = (h2 / 3 % 8) + (h2.count_ones() as usize);
    println!("f12: {:04} {} {}", x0, x2, q1);
    x2
}
fn f13(p0: i8, p1: usize, p2: i16) -> u64 {
    let x0: u128 = match 255u32 % (127 as u32) { 0 => 5u128 + (2 as u128), 1..=50 => 31000000217u128 * (0 as u128), _ => 2u128.saturating_pow(0) };
    let x1 = big_of(x0 | x0, x0 - x0);
    let mut x2: u64 = (((100 as u8) as i128) as u64);
    x2 /= (if p0 <= p0 { 31u64 } else { 1099511627776u64 });
    x2 ^= (1000i16 as u64);
    println!("f13: {} {} {:X}", x0, x1, x2);
    x2
}
fn f14(p0: u8, p1: u8, p2: i64) -> u32 {
    let mut x0 = (if p0 < p1 { 1000003u64.checked_mul(65536u64).unwrap_or(4294967295u64) } else { 31u64.checked_sub(0u64).unwrap_or((1000 as u64)) });
    x0 /= 65536u64.abs_diff(2u64);
    x0 *= 3u64 * 65535u64;
    x0 += 128u64 + 65535u64;
    let x1 = (((3i8 | 31i8) + (if x0 >= x0 { 10i8 } else { 127i8 })).count_zeros() as u64);
    let x2 = !(255 as i16);
    let q3 = (x0 & 65535u64) < (p0 as u64);
    let l4: Vec<usize> = vec![256usize.checked_div(127usize).unwrap_or(128usize), ((256u32 <= (10 as u32)) as usize), (65535 as usize)];
    let x4 = *l4.iter().min().unwrap();
    let h5 = (((1000003 as u64) as u64) % (x0.count_ones() as u64)) as usize;
    let x5 = ((h5 + 0) as u64 as usize & 1) + (h5 / 1000 % 2);
    let mut x6 = ((128 as u32) + 3u32).checked_sub(1u32.overflowing_sub(5u32).0).unwrap_or(1u32);
    x6 %= (p1 as u32);
    x6 += 200u32.trailing_zeros();
    x6 /= 100u32.saturating_add(65535u32);
    println!("f14: {:>6} {} {:>6} {} {} {:>6} {}", x0, x1, x2, x4, x5, x6, q3);
    x6
}
fn f15(p0: u8, p1: u32) -> i8 {
    let mut x0 = (if (2 as u16) >= (128 as u16) { 2147483648i64 } else { (10 as i64) }) + ((65535 as i64) * 16777619i64);
    x0 ^= 31000000217i64.pow(0);
    let x1: u128 = ((1099511627776u64 ^ 1000u64) as u128) * 256u128;
    let q2 = (1009i32 >> 25) < (256i32 ^ (5 as i32));
    let x3 = big_of(2u64, (if 127u64 != 5u64 { 1u64 } else { 2147483648u64 }));
    let x4: i8 = (0i8.min((5 as i8)) / (2i32 as i8)) / 0i8.overflowing_sub(5i8).0.abs();
    println!("f15: {:04} {} {:08b} {} {}", x0, x1, x3, x4, q2);
    x4
}
fn f16(p0: u8, p1: u8, p2: u128, p3: u32, p4: u8) -> u128 {
    let mut m0: std::collections::BTreeMap<u8, u8> = std::collections::BTreeMap::new(); m0.insert((p0 as u8), p4.rem_euclid(p0)); *m0.entry(p4.rem_euclid(p0)).or_insert(255u8) ^= 1; let x0 = *m0.values().max().unwrap();
    let mut x1: i16 = (if 1u64 >= 2147483648u64 { (0 as i16) } else { 255i16 }); for i in 1..=5 { x1 = x1.wrapping_mul(100i16).wrapping_add(i as i16); x1 ^= x1 >> 3; }
    let x2: usize = (((5u64 % 65535u64) ^ (0i64.trailing_zeros() as u64)) as usize);
    let mut x3 = 1009i64;
    x3 %= ((p4 != x0) as i64);
    let x4 = 3u64;
    let x5: u128 = ((p2 & p2) - p2.checked_div(1009u128).unwrap_or(p2)).rem_euclid(p2);
    println!("f16: {:X} {:04} {:?} {:04} {} {}", x0, x1, x2, x3, x4, x5);
    x5
}
fn f17(p0: i128, p1: i16) -> u8 {
    let x0 = (((3i8 as i128) as u8).count_ones() as u8);
    let (t1, x1): (u32, i64) = ((0i8.count_ones() as i16).count_ones(), ((31 as u64).swap_bytes() as i64));
    let mut x2: u8 = ((65536i32 != 100i32) as u8) | (7u8 + x0);
    x2 -= x0.checked_sub(x0).unwrap_or(x0);
    x2 >>= 3;
    let mut s3 = Pair { a: 256u64 * 3u64, b: 0u8 }; s3.a *= 255u64 << ((3 as i32) & 3); s3.b += 1; let x3 = s3.a;
    let x4 = 127i32 + ((x3 as i32) | 7i32.checked_div(1009i32).unwrap_or((127 as i32)));
    let mut x5: u8 = x0;
    x5 >>= 2;
    println!("f17: {} {} {:X} {} {:08b} {:04} {}", x0, x1, x2, x3, x4, x5, t1);
    x5
}
fn f18(p0: u32, p1: usize, p2: usize) -> i16 {
    let mut n0 = 10u8 % (3 as u8); let mut x0: u8 = 0; while n0 > 0 { x0 ^= n0 % 10; n0 /= 10; }
    let x1: i8 = (((256 as i16) as u16) as i8) * 3i8.checked_sub(127i8).unwrap_or(10i8).saturating_sub(3i8.overflowing_mul(5i8).0);
    let l2: Vec<i32> = vec![128i32 + 1009i32, (65536 as i32).reverse_bits(), (7i64 as i32)];
    let x2 = l2.iter().filter(|&&x| x > 0i32.rotate_right(6)).count();
    let l3: Vec<u8> = vec![x0 + x0, x0.overflowing_mul(x0).0, x0, (200i32.trailing_zeros() as u8)];
    let x3 = *l3.iter().max().unwrap();
    let x4: i16 = (256 as i16);
    println!("f18: {:08b} {:08b} {} {:X} {:?}", x0, x1, x2, x3, x4);
    x4
}
fn f19(p0: u8, p1: i64, p2: i128, p3: i128) -> usize {
    let x0 = (-(if 1000003i32 < 127i32 { 7i32 } else { 65535i32 })) / (if 3i32 == 5i32 { 0i32 << 5 } else { 3i32 / 2i32 });
    let l2: Vec<u16> = vec![((0isize != 5isize) as u16), 256u16 ^ 1u16, (16777619u32.count_ones() as u16), 10u16.overflowing_sub(1009u16).0];
    let x2 = *l2.iter().min().unwrap();
    let h3 = (127u64 | (5 as u64)).checked_div((1009u32.count_zeros() as u64)).unwrap_or(65535u64) as usize;
    let x3 = (h3 / 3 % 8) + ((h3 + 0) as u64 as usize & 7);
    let x4 = ((p0.count_ones() as u8) as u32) + (65536u32.overflowing_sub(7u32).0 ^ 100u32);
    let x5 = (p1.leading_zeros() as i16);
    let l6: Vec<u64> = vec![4294967295u64 >> 4, (if x0 > 0i32 { (10 as u64) } else { 2147483648u64 })];
    let x6 = l6.iter().filter(|&&x| x > (16777619 as u64) - (1000003 as u64)).count();
    println!("f19: {} {:>6} {} {} {:x} {}", x0, x2, x3, x4, x5, x6);
    x6
}
fn f20(p0: u16, p1: u64, p2: usize, p3: i32, p4: u8) -> usize {
    let h0 = ((p1 + p1) >> (100u32 & 7)) as usize;
    let x0 = ((h0 >> 13) & 1) + (h0.count_ones() as usize);
    let l1: Vec<isize> = vec![65535isize.wrapping_sub(65536isize), 100isize, (p4.trailing_zeros() as isize), 1000003isize - 2isize];
    let x1 = l1.iter().filter(|&&x| x > 1000003isize.signum()).count();
    let h2 = ((2i8 > (7 as i8)) as u64) as usize;
    let x2 = (h2 / 3 % 2) + (h2 & 1);
    let q3 = (x2 + p2) == x1.checked_sub(p2).unwrap_or(x1);
    println!("f20: {:04} {} {} {}", x0, x1, x2, q3);
    x2
}
fn f21(p0: i32, p1: isize, p2: u16) -> i64 {
    let mut x0 = p0; for i in 0..2u64 { x0 = (x0 + (i as i32)) ^ 3i32; }
    let x1 = (((5u8 + (31 as u8)) as i64).count_ones() as i64);
    let x2 = ((255u8.overflowing_add(127u8).0.count_zeros() as u8) as i64);
    let x3 = ((4294967295u32.count_ones() as u64) as i64).wrapping_add((x2 + x1).saturating_pow(4));
    println!("f21: {} {:08b} {:#x} {}", x0, x1, x2, x3);
    x3
}
fn f22(p0: u8, p1: i32, p2: u8, p3: i128, p4: u128) -> i64 {
    let x0: i64 = (1i64 * (100i32 as i64)) % (if 256u16 != 1u16 { (p1 as i64) } else { 256i64 });
    let mut x1: i64 = x0 * (x0 >> 17);
    x1 >>= 0;
    x1 *= x0 << (2i32 & 3);
    let l2: Vec<i128> = vec![p3.rem_euclid(p3), p3.checked_div(p3).unwrap_or(p3)];
    let mut s2 = l2.clone(); s2.sort(); let x2 = s2[1];
    let q3 = ((x1 < x0) as i64) >= x1.wrapping_pow(4);
    let mut x4 = (if 3i8 <= 0i8 { x1 } else { 1000i64 }).saturating_sub(x0 * 31i64);
    x4 *= x1 * x0;
    let x5: usize = (((200u128 as usize) as i64) as usize);
    let s6 = Pair { a: (if 127i8 != 0i8 { x0 } else { x1 }).max((31000000217i64.count_ones() as i64)), b: ((3i8 != 100i8) as u32) }; let x6 = s6.a;
    println!("f22: {} {:X} {:b} {:x} {} {:b} {} {:>6}", x0, x1, x2, x4, x5, x6, q3, s6.b);
    x6
}
fn f23(p0: isize, p1: u32, p2: usize, p3: i128, p4: u32) -> i8 {
    let h0 = 1099511627776u64 as usize;
    let x0 = (h0.count_ones() as usize) + ((h0 + 0) as u64 as usize & 255);
    let x1 = big_of(((127i16 == 3i16) as i32), 16777619i32);
    let x2 = ((7 as i8) << 1) / (10 as i8).saturating_mul(1i8).overflowing_add(1i8 & (127 as i8)).0;
    let q3 = (p4 as i32) > (if x1 < 0i32 { x1 } else { x1 });
    println!("f23: {} {} {:08b} {}", x0, x1, x2, q3);
    x2
}
fn f24(p0: u8, p1: i16, p2: i32, p3: i16, p4: usize) -> usize {
    let h0 = (((5 as u64) & 31u64) as u64) as usize;
    let x0 = (h0 & 255) + (h0.count_ones() as usize);
    let x1: usize = ((100u64.overflowing_add((65536 as u64)).0.wrapping_mul(1099511627776u64.overflowing_mul(65535u64).0) as usize) ^ ((100u64.overflowing_add((65536 as u64)).0.wrapping_mul(1099511627776u64.overflowing_mul(65535u64).0) as usize) >> 11)) & 255;
    let x2 = 10u32.swap_bytes().reverse_bits() % ((3u8 as i32) as u32);
    let x3 = ((5u128 * 3u128).wrapping_sub((5 as u128) + 127u128).trailing_zeros() as u16);
    let x4 = (if x3 == (255 as u16) { 128i64 } else { 65535i64 }).abs().wrapping_add(31000000217i64 / (2147483648i64 ^ 31i64));
    let x5 = (((p2 as u64).wrapping_neg() as usize) ^ (((p2 as u64).wrapping_neg() as usize) >> 9)) & 7;
    let q6 = x4.wrapping_add(31000000217i64) < ((128 as isize) as i64);
    println!("f24: {:?} {} {} {} {} {} {}", x0, x1, x2, x3, x4, x5, q6);
    x5
}
fn f25(p0: i32, p1: u16) -> usize {
    let x0: i32 = p0.signum();
    let x1 = 31i64.overflowing_add((if 7i8 != 2i8 { 7i64 } else { 5i64 })).0 | 16777619i64;
    let x2 = (p0.checked_div(p0).unwrap_or(p0) | 3i32.checked_add(x0).unwrap_or(p0)) & (((65535 as i32) / p0) - x0);
    let l3: Vec<usize> = vec![(if 2147483648u128 == 1000003u128 { 1009usize } else { 127usize }), (127u64 as usize) % 1000];
    let mut s3 = l3.clone(); s3.sort(); let x3 = s3[1];
    println!("f25: {:08b} {} {:08b} {:>6}", x0, x1, x2, x3);
    x3
}
fn f26(p0: u64, p1: i64, p2: i32, p3: i32) -> u32 {
    let l0: Vec<u32> = vec![(p1 as u32), 31u32 | 200u32, 255u32 - 5u32];
    let x0 = l0[((p0 ^ p0) % 3) as usize];
    let mut x1: isize = (128 as isize) + (0i32 as isize);
    x1 >>= 19;
    x1 &= 10isize.checked_div(200isize).unwrap_or(1009isize);
    x1 &= 255isize % 127isize;
    let x2: u32 = ((p2.count_ones() as i32) as u32);
    let x3: u32 = x0;
    let mut m4: std::collections::BTreeMap<u32, u32> = std::collections::BTreeMap::new(); m4.insert(7u32 >> (x0 & 15), (if p1 > 2147483648i64 { x2 } else { x0 })); *m4.entry((if p1 > 2147483648i64 { x2 } else { x0 })).or_insert(127u32) ^= 1; let x4 = *m4.values().max().unwrap();
    println!("f26: {:X} {} {:04} {} {:b}", x0, x1, x2, x3, x4);
    x4
}
fn f27(p0: i32, p1: u64, p2: u32) -> u32 {
    let x0 = ((p2.reverse_bits() << 17).count_ones() as i64);
    let l1: Vec<usize> = vec![(p1 as usize), 16777619usize];
    let x1 = l1[((7u8 | 255u8) % 2) as usize];
    let x2: u8 = (((if p1 <= 10u64 { (255 as i64) } else { x0 }) ^ (p1.count_zeros() as i64)).leading_zeros() as u8);
    let (t3, x3): (u16, u8) = (100u16.wrapping_sub(65535u16).reverse_bits(), x2);
    let x4 = (p2 * p2.saturating_sub(p2)) * ((x0 * x0) as u32);
    let mut x5 = x0.saturating_add(x0) * ((31i8 != 2i8) as i64);
    x5 &= x0.saturating_mul(5i64);
    let x6: u32 = 256u32;
    println!("f27: {} {:>6} {} {:#x} {} {} {} {:?}", x0, x1, x2, x3, x4, x5, x6, t3);
    x6
}
fn f28(p0: i64, p1: i16, p2: isize, p3: i32) -> isize {
    let h0 = ((0 as u64) + 16777619u64).saturating_add((5usize as u64)) as usize;
    let x0 = (h0 / 7 % 8) + (h0 % 7);
    let x1 = -((3u8 + 1u8).count_ones() as i64);
    let x2: u32 = ((1000u16 as u32) as u32).wrapping_sub(((p1 >= p1) as u32).rotate_left(10));
    let x3 = 1099511627776u128;
    let mut x4: u64 = (10 as u64).max(65535u64); for i in 1..=3 { x4 = x4.wrapping_mul(1u64).wrapping_add(i as u64); x4 ^= x4 >> 3; }
    let x5 = (1i128 as isize).saturating_pow(2) >> ((65536 as i32) & 7);
    println!("f28: {} {:X} {} {} {:X} {:>6}", x0, x1, x2, x3, x4, x5);
    x5
}
fn f29(p0: i32, p1: i128, p2: u8, p3: u128) -> isize {
    let q0 = (256 as i64).abs() <= ((1099511627776i64 != 2147483648i64) as i64);
    let l1: Vec<u32> = vec![65535u32.checked_sub(1u32).unwrap_or(65536u32), 255u32.saturating_pow(0), (16777619 as u32) << (p2 & 7)];
    let x1 = *l1.iter().min().unwrap();
    let (t2, x2): (u16, i16) = (((127 as u16) * 128u16).rem_euclid((if 3u64 <= 31000000217u64 { 100u16 } else { 1u16 })), (200u32.trailing_zeros() as i16) ^ (if p2 == p2 { 100i16 } else { (5 as i16) }));
    let x3: u8 = ((100u8 | p2) - (x1 as u8)) + ((p3 as u128) as u8);
    let x4 = (16777619i64 as u8);
    let q5 = (1u8 << 5) > p2;
    let x6: isize = (127isize.wrapping_pow(3) ^ 1000003isize.div_euclid(10isize)) >> ((31u8 + 1u8) & 7);
    println!("f29: {:?} {:#x} {} {:#x} {} {} {:#x} {}", x1, x2, x3, x4, x6, q0, t2, q5);
    x6
}
fn main() {
    println!("= {}", f0(-5530467750, 7, -1, 177));
    println!("= {}", f0(99, 0, 2, 7));
    println!("= {}", f0(7, 7, 15, 2147483647));
    println!("= {}", f1(255, 972923865141, 99));
    println!("= {}", f2(177, 2, 32766, 1));
    println!("= {}", f3(-1073741824, 1));
    println!("= {}", f4(1, 2, 0, -1, 16383));
    println!("= {}", f4(18446744073709551615, 7, 11, 170141183460469231731687303715884105727, 99));
    println!("= {}", f5(99, 2, 2));
    println!("= {}", f5(1035512077, 99, 255));
    println!("= {}", f5(7, 65535, 0));
    println!("= {}", f6(0, 112, 7, 99, 18446744073709551614));
    println!("= {}", f6(65535, 7, 0, 2, 7));
    println!("= {}", f7(7, 0, -1073741824, 2));
    println!("= {}", f7(1, 15, -2, 1));
    println!("= {}", f7(99, 218, 0, 7));
    println!("= {}", f8(0, 2147483646));
    println!("= {}", f8(i64::MIN, 1293006716));
    println!("= {}", f9(18446744073709551615, 15, 0, 1, 90));
    println!("= {}", f9(7, 99, 2, 1, 99));
    println!("= {}", f9(18446744073709551614, 2147483647, 18446744073709551615, 2, 18446744073709551615));
    println!("= {}", f10(4294967295, 0, 2, 9223372036854775807, 0));
    println!("= {}", f10(2, 170141183460469231731687303715884105727, 7, 9223372036854775807, 65029));
    println!("= {}", f10(4294967294, 7, 0, 1, 0));
    println!("= {}", f11(2, 1));
    println!("= {}", f11(99, 4294967295));
    println!("= {}", f12(27320, 1000, 99, 18446744073709551614));
    println!("= {}", f12(i16::MIN, 0, 247, 7));
    println!("= {}", f12(-16384, 1, 340282366920938463463374607431768211454, 2));
    println!("= {}", f13(127, 1, 16383));
    println!("= {}", f14(127, 2, 9223372036854775807));
    println!("= {}", f15(127, 652332201));
    println!("= {}", f15(2, 7));
    println!("= {}", f16(127, 100, 340282366920938463463374607431768211454, 2, 1));
    println!("= {}", f17(85070591730234615865843651857942052863, 16383));
    println!("= {}", f17(85070591730234615865843651857942052863, -2));
    println!("= {}", f17(1, 1));
    println!("= {}", f18(0, 7, 99));
    println!("= {}", f19(1, 4611686018427387903, -2, -34375));
    println!("= {}", f19(1, 9223372036854775806, 1, 2));
    println!("= {}", f20(38962, 4462841617446635049, 1000, 1073741823, 7));
    println!("= {}", f21(2, 505325247534, 65535));
    println!("= {}", f21(i32::MIN, -5, 7));
    println!("= {}", f22(8, -2, 1, 530098895, 61));
    println!("= {}", f23(2, 2147483647, 7, 1, 2147483647));
    println!("= {}", f23(7, 4294967295, 1, 1, 2));
    println!("= {}", f24(254, 2, 2147483647, -16384, 99));
    println!("= {}", f24(127, -16384, -1073741824, 0, 1));
    println!("= {}", f24(0, -1, i32::MIN, 32767, 1639563785));
    println!("= {}", f25(i32::MIN, 1));
    println!("= {}", f26(7, 11509, i32::MIN, 0));
    println!("= {}", f26(99, -1, 2, 2147483646));
    println!("= {}", f27(7, 0, 0));
    println!("= {}", f28(-2, -1, 99, 0));
    println!("= {}", f28(2, 0, 1, i32::MIN));
    println!("= {}", f29(1073741823, 170141183460469231731687303715884105726, 255, 0));
    println!("= {}", f29(-1, 170141183460469231731687303715884105727, 101, 1));
    println!("= {}", f29(1073741823, 85070591730234615865843651857942052863, 127, 7));
}
