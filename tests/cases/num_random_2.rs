// Generated: random integer expressions over every type, none of which overflow.
#![allow(warnings, arithmetic_overflow, unconditional_panic)]
#![cfg_attr(rustfmt, rustfmt_skip)]
struct Pair<A, B> { a: A, b: B }
fn big_of<T: PartialOrd>(a: T, b: T) -> T { if a >= b { a } else { b } }
fn f0(p0: i8, p1: usize, p2: isize) -> i64 {
    let mut x0: u64 = 1000u64.reverse_bits();
    x0 <<= 17;
    let s1 = Pair { a: (100i32 % (3 as i32)) & (x0.leading_zeros() as i32), b: ((1099511627776u128 as u8).count_zeros() as usize) }; let x1 = s1.a;
    let l2: Vec<i64> = vec![(256 as i64).signum(), 31000000217i64 * 1000003i64, (2u128 as i64)];
    let x2 = *l2.iter().max().unwrap();
    println!("f0: {} {} {:?} {}", x0, x1, x2, s1.b);
    x2
}
fn f1(p0: i32, p1: i32, p2: u8, p3: u16) -> isize {
    let x0 = (p3 as u64) + 1099511627776u64;
    let (t1, x1): (i64, i8) = (((7 as u8).swap_bytes() as i64), -(0 as i8).rotate_right(7));
    let x2 = (((1000003i32 != 16777619i32) as i32) as u8);
    let (t3, x3): (u64, u64) = (((65536isize < 31isize) as u64) * (x0 | x0), ((7u64 % x0) as u64));
    let h4 = (3i16.trailing_zeros() as u64).checked_sub((if (16777619 as u32) < 65536u32 { x3 } else { x3 })).unwrap_or(x0) as usize;
    let x4 = (h4 & 255) + (h4.count_ones() as usize);
    let mut x5: usize = x4.max(x4).min((if (100 as u64) <= (7 as u64) { x4 } else { x4 }));
    x5 ^= (31000000217i128 as usize);
    x5 ^= (x3 as usize) & 1;
    x5 *= x4.checked_add(x4).unwrap_or(x4);
    let mut x6: isize = (p3.trailing_zeros() as isize) * 127isize.saturating_pow(2);
    x6 >>= 18;
    x6 += (x0 as isize);
    println!("f1: {:08b} {:08b} {} {:#x} {:04} {:?} {} {:#x} {}", x0, x1, x2, x3, x4, x5, x6, t1, t3);
    x6
}
fn f2(p0: usize, p1: usize, p2: i32, p3: usize, p4: u32) -> i64 {
    let l0: Vec<u8> = vec![(2u128 as u8), (if p4 >= p4 { 100u8 } else { 255u8 }), 7u8 % (31 as u8)];
    let x0 = l0[((7i128 as u8) % 3) as usize];
    let x1: usize = (((if (31 as u64) <= 1000003u64 { 1099511627776u64 } else { (1009 as u64) }) as usize) % 31).abs_diff(((1000i64 / 65535i64).trailing_zeros() as usize));
    let mut x2: i64 = (1009u64.min(18446744073709551615u64) as i64);
    x2 *= 65535i64 << (p4 & 7);
    println!("f2: {:b} {} {:08b}", x0, x1, x2);
    x2
}
fn f3(p0: isize, p1: u64, p2: isize, p3: i128, p4: u32) -> u16 {
    let q0 = (if 200i64 >= 5i64 { 128u8 } else { 7u8 }) < (128 as u8).wrapping_neg();
    let l1: Vec<u64> = vec![(p2 as u64), ((128u8 != 1u8) as u64)];
    let x1 = l1[(if p2 < p2 { 7usize } else { (3 as usize) }) % l1.len()];
    let x2 = (p1.wrapping_neg() % (if p4 > p4 { p1 } else { x1 })).overflowing_sub((65535 as u64)).0;
    let (t3, x3): (i8, u64) = ((100i8 - 2i8) >> 5, (p1 as u64));
    let x4 = (p2 - p0).clamp(0, 5) ^ ((p4 as isize) ^ (p3 as isize));
    let x5: u16 = (((127i64 as i32) & 16777619i32) as u16);
    println!("f3: {:04} {} {:x} {:04} {} {} {}", x1, x2, x3, x4, x5, q0, t3);
    x5
}
fn f4(p0: i64, p1: i8, p2: u8, p3: u32, p4: u16) -> i32 {
    let x0 = ((0u128 + 10u128) as i64).saturating_pow(1);
    let x1: isize = 1009isize;
    let x2: i32 = (5i32 >> 1).saturating_mul(7i32) ^ (p0 as i32).saturating_add(1009i32.wrapping_sub((10 as i32)));
    println!("f4: {:08b} {} {:X}", x0, x1, x2);
    x2
}
fn f5(p0: u128, p1: i64, p2: u32, p3: u32, p4: i32) -> usize {
    let h0 = ((1000usize as u64) + 4294967295u64.checked_sub(2u64).unwrap_or(200u64)) as usize;
    let x0 = (h0 / 7 % 2) + ((h0 + 0) as u64 as usize & 1);
    let x1: i8 = (5u64 as i8).checked_add(5i8 * 10i8).unwrap_or((100 as i8)).max(((p2 % 1000u32) as i8));
    let x2 = ((p0.wrapping_pow(0) % 1009u128.saturating_add(p0)) as usize);
    let q3 = (p2 << (100u8 & 15)) == (0isize as u32);
    let h4 = ((256u64 * 2u64) & (if x2 > x2 { 31u64 } else { 65536u64 })) as usize;
    let x4 = ((h4 + 0) as u64 as usize & 1) + ((h4 ^ 10) % 10);
    let l5: Vec<i64> = vec![p1 & p1, p1.overflowing_sub(p1).0];
    let x5 = l5.iter().filter(|&&x| x > (p2.count_ones() as i64)).count();
    let q6 = p4.overflowing_mul(p4).0 == p4.overflowing_mul(p4).0;
    println!("f5: {} {:#x} {} {} {:>6} {} {}", x0, x1, x2, x4, x5, q3, q6);
    x5
}
fn f6(p0: u32, p1: i8, p2: i64, p3: u64, p4: u64) -> usize {
    let l0: Vec<i128> = vec![1099511627776i128 + 31000000217i128, (255u8 as i128)];
    let x0 = l0.iter().filter(|&&x| x > ((10 as i32) as i128)).count();
    let x1: u16 = ((1009u16 as u128) as u16) >> (1009i32.saturating_sub((2 as i32)) & 7);
    let x2 = p1 % (p2.pow(3) as i8);
    let x3 = 10i32;
    let l5: Vec<usize> = vec![x0.checked_mul(x0).unwrap_or(x0), x0.wrapping_add(x0)];
    let x5 = *l5.iter().max().unwrap();
    println!("f6: {:>6} {} {:b} {:08b} {}", x0, x1, x2, x3, x5);
    x5
}
fn f7(p0: u64, p1: u32, p2: usize, p3: i32, p4: u32) -> u64 {
    let l0: Vec<i32> = vec![3i32 + p3, p3];
    let x0 = *l0.iter().max().unwrap();
    let x1: i64 = (if p2.wrapping_sub(p2) == (((65536 as i128) >= 100i128) as usize) { (((p2 == p2) as i64) as i64) } else { (7i64 >> 1) & (1000003i64 % 31i64) });
    let mut s2 = Pair { a: x1 + x1, b: 0u8 }; s2.a &= (if p0 != p0 { x1 } else { x1 }); s2.b += 1; let x2 = s2.a;
    let mut n3 = p0 % p0; let mut x3: u64 = 0; while n3 > 0 { x3 ^= n3 % 10; n3 /= 10; }
    println!("f7: {:b} {:#x} {:08b} {}", x0, x1, x2, x3);
    x3
}
fn f8(p0: u8, p1: u32, p2: i32) -> u8 {
    let x0 = (((2i128 as i64) >> (p0 & 7)).count_zeros() as isize);
    let l1: Vec<u32> = vec![p1.clamp(5, 20), (if 127u64 == 1000003u64 { p1 } else { p1 }), p1.wrapping_shl(23)];
    let x1 = l1.iter().fold(0u32, |a, b| a.wrapping_add(*b));
    let mut m2: std::collections::BTreeMap<u32, u32> = std::collections::BTreeMap::new(); m2.insert((p2 as u32), (if 65535u64 == 5u64 { p1 } else { x1 })); *m2.entry((if 65535u64 == 5u64 { p1 } else { x1 })).or_insert(1000u32) ^= 1; let x2 = *m2.values().max().unwrap();
    let x3: i128 = match 200i64 + 200i64 { 1 => 2147483648i128.reverse_bits(), 2..=100 => 1i128, _ => 7i128 >> 28 };
    let q5 = (p2 as u32) >= x1.overflowing_sub(x2).0;
    let x6 = ((2147483648i64 >= (16777619 as i64)) as u8).checked_add(p0 << (p2 & 3)).unwrap_or(p0);
    println!("f8: {} {:04} {:>6} {} {} {}", x0, x1, x2, x3, x6, q5);
    x6
}
fn f9(p0: i32, p1: u32, p2: i32) -> i32 {
    let x0 = ((((3 as u8) as i64) << 21) as i32);
    let (t1, x1): (u8, usize) = ((200u8.saturating_pow(1).leading_zeros() as u8), (((127 as i16) < 0i16) as usize) << ((1009 as u32) & 7));
    let x2 = (p2.overflowing_sub(p2).0 as i64).wrapping_shl(50);
    let x3 = ((-(x0 + p2)) as u64);
    let mut x4 = 128u8;
    x4 &= 5u8.clamp(5, 120);
    let l5: Vec<i32> = vec![x0.max(p2), (x0 as i32), p2 << 13, (if x0 != p2 { p2 } else { p2 })];
    let x5 = *l5.iter().min().unwrap();
    let x6 = big_of(p0 ^ 256i32, ((x4 == x4) as i32));
    println!("f9: {} {} {} {:08b} {} {:?} {} {:x}", x0, x1, x2, x3, x4, x5, x6, t1);
    x6
}
fn f10(p0: u32, p1: u64, p2: u16, p3: i64) -> i16 {
    let h0 = (!(31usize as u64)) as usize;
    let x0 = (h0 % 1000) + (h0 & 7);
    let h1 = p1 as usize;
    let x1 = (h1 % 1000) + ((h1 + 0) as u64 as usize & 7);
    let x2 = big_of(p0 * p0, p0 * p0);
    let l3: Vec<i64> = vec![p3 << 25, p3.swap_bytes(), p3.wrapping_shl(32), ((1u32 == x2) as i64)];
    let x3 = l3.iter().fold(0i64, |a, b| a.wrapping_add(*b));
    let x4: u8 = 5u8;
    let x5 = 1i16;
    println!("f10: {} {} {:b} {} {} {:#x}", x0, x1, x2, x3, x4, x5);
    x5
}
fn f11(p0: u64, p1: u32, p2: i64) -> isize {
    let x0: i16 = ((p1 <= p1) as i16) - (((7 as usize) >= (1000 as usize)) as i16);
    let q1 = (16777619usize & (100 as usize)) != (1009i32 as usize);
    let x2: u32 = p2.count_zeros();
    let x3: isize = ((128usize ^ 100usize) as isize);
    println!("f11: {:x} {} {} {}", x0, x2, x3, q1);
    x3
}
fn f12(p0: i8, p1: i32, p2: i32, p3: isize, p4: usize) -> isize {
    let x0 = ((7i128 >= 65535i128) as usize).wrapping_pow(0) + ((if 255i64 == 1009i64 { (65536 as i64) } else { (31 as i64) }).count_zeros() as usize);
    let x1: u32 = [(p2.trailing_zeros() as u16), (127i128 as u16), 65535u16.rotate_right(12)].iter().map(|&x| x as u32).sum();
    let l2: Vec<u64> = vec![1000003u64 + 4294967295u64, (200u8 as u64)];
    let x2 = l2.iter().filter(|&&x| x > 127u64.checked_mul(1000003u64).unwrap_or(65536u64)).count();
    let mut x3 = ((x0 > x2) as i32);
    x3 *= ((p2 != p1) as i32);
    x3 /= p2;
    let x4: isize = p3;
    println!("f12: {:04} {:>6} {} {} {}", x0, x1, x2, x3, x4);
    x4
}
fn f13(p0: u32, p1: usize, p2: i32, p3: i32) -> u32 {
    let (t0, x0): (u64, isize) = ((p2 as u64).overflowing_add((0u8.trailing_zeros() as u64)).0, 127isize.rem_euclid(255isize).overflowing_mul(100isize).0);
    let mut x1 = (p1 >> 3) + p1;
    let x2 = ((7i64.count_zeros() as u128) as u32).overflowing_sub((0u32 / p0).checked_div(p0).unwrap_or(1u32)).0;
    let l3: Vec<u32> = vec![3u32 | x2, (100 as u32), 1009i64.count_ones(), ((65535u16 <= 65535u16) as u32)];
    let x3 = *l3.iter().min().unwrap();
    let x4 = (255u64.overflowing_add(5u64).0 >> (x3 & 15)).rotate_left(42);
    let x5: u32 = [p2 << 9, p2.overflowing_mul(p3).0, (0u16.count_zeros() as i32)].iter().map(|&x| x as u32).sum();
    let q6 = (x5 << 30) == (p0 % x3);
    println!("f13: {:04} {} {} {} {} {:x} {} {}", x0, x1, x2, x3, x4, x5, t0, q6);
    x5
}
fn f14(p0: u32, p1: u32, p2: u8) -> u16 {
    let x0: i64 = (if (if 31i16 > 1000i16 { p2 } else { p2 }) > (if p0 <= p0 { p2 } else { p2 }) { 1i64 } else { ((100 as i8) as i64) << (100i32 & 3) });
    let x1: usize = (5usize << 19).min((14695981039346656037u64 as usize) % 3) / ((0usize + 0usize) ^ (31u8 as usize));
    let (t2, x2): (u64, u128) = ((128u16.leading_zeros() as u64).wrapping_mul(((p2 < p2) as u64)), (if x0 == x0 { 31000000217u128 % 2u128 } else { ((65535isize < (31 as isize)) as u128) }));
    let x3 = 65535i64;
    let x4 = (if (x1 | x1) < x1.overflowing_add(x1).0 { (65535i128 as i64) + (x0 ^ x3) } else { (31000000217i64 ^ x0) ^ x3 });
    let x5 = (if 1000i128 < (4294967295i128 * 7i128) { (if (10 as isize) != 1000003isize { 1000003u64.wrapping_sub(18446744073709551615u64) } else { 65536u64 % 14695981039346656037u64 }) } else { ((127i32 == 1000i32) as u64) & (3u64 & 2147483648u64) });
    let l6: Vec<u16> = vec![(1000i64 as u16), 1u16 % 5u16, 1u16, 0u16.swap_bytes()];
    let x6 = *l6.iter().min().unwrap();
    println!("f14: {:x} {:?} {:04} {:?} {} {} {} {:>6}", x0, x1, x2, x3, x4, x5, x6, t2);
    x6
}
fn f15(p0: u32, p1: i16, p2: u8, p3: u8) -> u8 {
    let x0 = p1.count_zeros().checked_div(((p1 <= 1000i16) as u32)).unwrap_or(p0).reverse_bits();
    let mut x1: isize = (if 31usize > 3usize { (31u8 as isize) } else { ((2 as u128).trailing_zeros() as isize) });
    x1 >>= 7;
    let mut x2 = 10i32 - 1i32; for i in 0..6u64 { x2 = (x2 * (i as i32)) ^ (7 as i32); }
    let x3 = ((x1 >> (p2 & 7)) | (x1 + x1)) * ((10i8 - 2i8) as isize);
    let x4 = ((10u128.overflowing_sub(200u128).0.leading_zeros() as u64) as u32);
    let l5: Vec<i8> = vec![0i8.saturating_mul(10i8), (x2 as i8), 2i8.overflowing_sub(100i8).0];
    let mut s5 = l5.clone(); s5.sort(); let x5 = s5[1];
    let l6: Vec<u8> = vec![p2.abs_diff(255u8), p2.reverse_bits()];
    let x6 = *l6.iter().min().unwrap();
    println!("f15: {} {} {} {} {} {} {:?}", x0, x1, x2, x3, x4, x5, x6);
    x6
}
fn f16(p0: i32, p1: i16, p2: i16, p3: u64, p4: i16) -> u64 {
    let mut s0 = Pair { a: (3 as i32) << (p0 & 3), b: 0u8 }; s0.a -= 100i32; s0.b += 1; let x0 = s0.a;
    let s1 = Pair { a: p3, b: ((5 as i64) * 128i64) / (1000003i64 | 65536i64) }; let x1 = s1.a;
    let x2 = p4.saturating_sub((((255 as u8) < 7u8) as i16));
    let x4 = 2147483648u64;
    println!("f16: {} {} {} {} {}", x0, x1, x2, x4, s1.b);
    x4
}
fn f17(p0: i16, p1: i64, p2: isize) -> i128 {
    let x0 = (if 1u16.checked_add(3u16).unwrap_or((10 as u16)) == (127 as u16) { 1000usize } else { ((2u64.div_euclid(7u64) as usize) / 7) % 2 });
    let x1 = ((if 10i16 >= (1009 as i16) { p1 } else { p1 }) as isize) * ((1009u16.count_ones() as isize) + p2);
    let h2 = ((128 as u8) as u64).abs_diff(1000u64.wrapping_neg()) as usize;
    let x2 = (h2 / 1000 % 2) + ((h2 + 0) as u64 as usize & 1);
    let x3 = ((x2 as u32).div_euclid(10u32 ^ 256u32) as u64);
    let x4 = ((1000003i32 as u64) * x3.overflowing_add((256 as u64)).0) | (x3 % 65535u64).rotate_left(21);
    let x5: i128 = ((127u128 | 2u128).count_ones() as i128);
    println!("f17: {} {} {} {:04} {:?} {:X}", x0, x1, x2, x3, x4, x5);
    x5
}
fn f18(p0: u8, p1: i16) -> u64 {
    let l0: Vec<u8> = vec![p0 & p0, (5i16.trailing_zeros() as u8), (65536i32 as u8)];
    let x0 = *l0.iter().max().unwrap();
    let x1: i32 = ((0i8 as i32) << 15).checked_div(127i32.saturating_sub((255 as i32)) >> 22).unwrap_or(200i32);
    let x2: u64 = (1099511627776u128 as u64).wrapping_sub((31u8 as u64) % (if 2usize < 7usize { 65536u64 } else { (5 as u64) }));
    let l3: Vec<i64> = vec![(7usize as i64), 128i64.clamp(1, 120), 31000000217i64.signum(), (200u128.leading_zeros() as i64)];
    let x3 = l3[((x1 - x1) % 4) as usize];
    let x4 = (if (x1 & x1) <= x1.saturating_pow(3) { ((x0 == p0) as u64) } else { (if x1 == x1 { x2 * 7u64 } else { (7 as u64) }) });
    println!("f18: {:x} {} {} {:b} {}", x0, x1, x2, x3, x4);
    x4
}
fn f19(p0: i64, p1: u64, p2: i32) -> u128 {
    let mut x0: i64 = (if (16777619 as usize) < 7usize { p0 >> (16777619u32 & 3) } else { (128i16.leading_zeros() as i64) });
    x0 ^= p0;
    x0 %= (p1.leading_zeros() as i64);
    let q1 = p2.wrapping_add(p2) <= (p2.leading_zeros() as i32);
    let l2: Vec<usize> = vec![100usize.rem_euclid((65535 as usize)), (255u16.count_zeros() as usize)];
    let x2 = l2.iter().fold(0usize, |a, b| a.wrapping_add(*b));
    let mut s3 = Pair { a: 31i16.div_euclid(1i16), b: 0u8 }; s3.a ^= ((100u16 < 10u16) as i16); s3.b += 1; let x3 = s3.a;
    let mut x4 = 128u16 >> 2;
    x4 %= 5u16.saturating_mul(7u16);
    x4 /= 31u16 + 2u16;
    let x5 = (if (31i8.count_ones() as i8) == ((128u128 < 5u128) as i8) { (if 255u8 >= 100u8 { x2 - x2 } else { x2 }) } else { x2 });
    let x6: u128 = match ((x5 >= x5) as u32) { 1 => (1000003 as u128), 2..=10 => 7u128, _ => 1u128 + 2147483648u128 };
    println!("f19: {:x} {} {} {} {} {:#x} {}", x0, x2, x3, x4, x5, x6, q1);
    x6
}
fn f20(p0: isize, p1: u64, p2: u16, p3: i64, p4: u128) -> i128 {
    let o0: Option<i64> = Some(((127i128 > 3i128) as i64)); let x0 = o0.unwrap_or(0);
    let h1 = p1.overflowing_mul(p1).0.min(p1.saturating_add(p1)) as usize;
    let x1 = (h1 / 7 % 8) + ((h1 + 0) as u64 as usize & 7);
    let l2: Vec<i16> = vec![(7i32 as i16), 3i16.checked_add((10 as i16)).unwrap_or(3i16), 255i16 * (3 as i16), 200i16];
    let mut s2 = l2.clone(); s2.sort(); let x2 = s2[2];
    let x3: i128 = ((x1.abs_diff(x1) / x1.clamp(100, 120)) as i128);
    println!("f20: {} {} {:b} {:04}", x0, x1, x2, x3);
    x3
}
fn f21(p0: isize, p1: i64, p2: u32) -> i64 {
    let x0 = 1i16;
    let x1 = ((10 as u64).leading_zeros() as u32);
    let o2: Option<u64> = Some((if x0 >= x0 { 256u64 } else { 1000u64 / 31000000217u64 })); let x2 = o2.unwrap_or(0);
    let q3 = (1000 as i32).checked_div(1000i32).unwrap_or(256i32) >= (1i32 | 100i32);
    let x4 = ((255u8 - 128u8) as i16).wrapping_shl(4);
    let l5: Vec<i64> = vec![p1.saturating_mul(p1), p1.saturating_add(p1), p1];
    let mut s5 = l5.clone(); s5.sort(); let x5 = s5[1];
    println!("f21: {:b} {} {} {:08b} {:x} {}", x0, x1, x2, x4, x5, q3);
    x5
}
fn f22(p0: i32, p1: u8, p2: u32) -> isize {
    let x0 = ((p2 % p2) & p0.trailing_zeros()) % (p2 + (p2 ^ p2));
    let x1 = (if (31000000217u64 & (127 as u64)) == (5i8 as u64) { ((p2 << 0) as isize) } else { ((100i64 > (3 as i64)) as isize) });
    let q2 = (2u16 % 1009u16) >= (128u16 + 0u16);
    let q3 = p1.saturating_sub(p1) == p1;
    println!("f22: {} {} {} {}", x0, x1, q2, q3);
    x1
}
fn f23(p0: i32, p1: u8, p2: i16) -> i32 {
    let q0 = (127 as u64) < 65536u64.overflowing_add(1000003u64).0;
    let x1: u16 = (31u16.wrapping_add(10u16) % 1000u16.checked_div(256u16).unwrap_or(0u16)).swap_bytes();
    let x2: i32 = (1i8 as i32).wrapping_neg();
    println!("f23: {} {} {}", x1, x2, q0);
    x2
}
fn f24(p0: i8, p1: usize, p2: u32, p3: u32, p4: isize) -> i64 {
    let x0: u64 = ((((100i32 != 3i32) as usize) as isize) as u64);
    let x1 = (((0 as i16) >> (255u8 & 3)) / (if x0 < x0 { 3i16 } else { 10i16 })).checked_div((255i16 + 2i16) + (((7 as i8) != p0) as i16)).unwrap_or(1009i16);
    let mut x2 = x0.abs_diff(x0).wrapping_sub(x0.min(x0));
    x2 /= x0 * x0;
    x2 *= x0.saturating_sub(x0);
    let x3 = ((if 65536u32 <= p2 { x1 } else { x1 }) as isize) + (p4.saturating_sub(p4) / (p4 * p4));
    let x4: i64 = ((2usize as i64) >> (7u8 & 3)) - ((if 255i32 > 200i32 { 4294967295i64 } else { 0i64 }) << (7i32 & 3));
    println!("f24: {:X} {:b} {} {} {}", x0, x1, x2, x3, x4);
    x4
}
fn f25(p0: usize, p1: isize, p2: u32, p3: i64) -> i64 {
    let h0 = ((128u64 << 3) + (((128 as i16) < (3 as i16)) as u64)) as usize;
    let x0 = (h0 / 3 % 8) + (h0 & 7);
    let l1: Vec<usize> = vec![(p0 as usize), p0 - p0];
    let x1 = l1[((128u64 + 0u64) % 2) as usize];
    let x2: i64 = [0u8 ^ 0u8, 255u8.clamp(0, 20), 1u8 / 255u8].iter().map(|&x| x as i64).sum();
    println!("f25: {} {} {}", x0, x1, x2);
    x2
}
fn f26(p0: u32, p1: u128, p2: u16, p3: usize, p4: usize) -> i8 {
    let x0 = (if p0 < p0 { 65536isize << (1000003i32 & 15) } else { (if p1 <= p1 { 65536isize } else { 200isize }) }) % (127isize.pow(3) << 17);
    let q1 = 1009i32.overflowing_mul((7 as i32)).0 > (7i32 << 27);
    let mut x2: i64 = (0 as i64).overflowing_mul(200i64).0 % (1000003i64 - 2147483648i64);
    x2 -= (31u64 as i64);
    x2 |= (if p4 <= (31 as usize) { 1000003i64 } else { 4294967295i64 });
    let h3 = (if p0 <= p0 { 1099511627776u64 } else { 10u64 }).wrapping_add(1099511627776u64 / 1u64) as usize;
    let x3 = ((h3 >> 33) & 255) + (h3 & 255);
    let x4 = 1009i16;
    let x5: u32 = (((if x0 >= 1009isize { 128u64 } else { 5u64 }) == (p0.leading_zeros() as u64)) as u32);
    let x6: i8 = 1i8 - ((7i128 / 1000003i128) as i8);
    println!("f26: {} {} {} {:?} {:>6} {:>6} {}", x0, x2, x3, x4, x5, x6, q1);
    x6
}
fn f27(p0: u64, p1: u64, p2: i128, p3: i8) -> i128 {
    let x0 = (((65536i32.count_ones() as i16) + (p1 as i16)) as i8);
    let x1 = ((if 1000i32 != 256i32 { (2 as u16).overflowing_sub(7u16).0 } else { (128usize as u16) }) as u32);
    let h2 = (x1.wrapping_neg() as u64) as usize;
    let x2 = ((h2 + 0) as u64 as usize & 1) + ((h2 ^ 7) % 7);
    let mut x3 = (31i32 as i128) * (3u16 as i128);
    x3 *= (2 as i128) / p2;
    println!("f27: {} {:b} {} {}", x0, x1, x2, x3);
    x3
}
fn f28(p0: u32, p1: isize, p2: u32, p3: i16, p4: i64) -> usize {
    let q0 = ((200 as i32) * 255i32) == 0i32.signum();
    let x1: u64 = (1000003u64 as u64).swap_bytes().checked_div((2147483648u64 | (100 as u64)).abs_diff((p3 as u64))).unwrap_or(1000u64);
    let x2: u32 = (p0.reverse_bits() | (p2 & p0)).saturating_mul(256u32);
    let l3: Vec<i16> = vec![p3.overflowing_sub(p3).0, 256i16 << 1, !200i16];
    let x3 = *l3.iter().max().unwrap();
    let x4: u64 = ((3u128.count_zeros() as u8).count_zeros() as u64).wrapping_mul(x1);
    let h5 = (10u16.count_ones() as u64) as usize;
    let x5 = (h5.count_ones() as usize) + ((h5 ^ 3) % 3);
    println!("f28: {:>6} {} {} {:08b} {} {}", x1, x2, x3, x4, x5, q0);
    x5
}
fn f29(p0: i32, p1: u64, p2: u32, p3: i32, p4: u8) -> i64 {
    let x0 = (5usize.checked_sub(65536usize).unwrap_or(127usize) * (7usize | 65536usize)) - (100usize.saturating_pow(0) & (10usize * 100usize));
    let o2: Option<u128> = Some(((if 2i8 == 0i8 { p3 } else { p0 }).count_zeros() as u128)); let x2 = o2.unwrap_or(0);
    let x3 = 3u32.saturating_pow(3);
    const C4: i8 = 100i8; let x4 = (2i8 / 100i8) ^ C4;
    let l5: Vec<u64> = vec![p1 | p1, p1 & p1, p1 % p1, (p3 as u64)];
    let x5 = *l5.iter().min().unwrap();
    let mut x6 = ((if x4 == x4 { 1000u16 } else { 1000u16 }) as i64);
    x6 ^= 1000003i64 - (16777619 as i64);
    x6 *= 200i64 | 0i64;
    println!("f29: {} {:>6} {:#x} {} {:>6} {:#x}", x0, x2, x3, x4, x5, x6);
    x6
}
fn main() {
    println!("= {}", f0(-74, 23440, 7));
    println!("= {}", f1(i32::MIN, 2147483647, 5, 20750));
    println!("= {}", f2(99, 2, 2147483646, 99, 2147483647));
    println!("= {}", f3(1000, 1, -5, 7, 99));
    println!("= {}", f3(-2762217153, 9223372036854775807, 2, 1, 2222));
    println!("= {}", f3(7, 18446744073709551614, 1000, -940470699541, 1));
    println!("= {}", f4(-4611686018427387904, 126, 254, 1, 46390));
    println!("= {}", f4(-1, -64, 255, 0, 7));
    println!("= {}", f5(0, 4611686018427387903, 99, 2, 1073741823));
    println!("= {}", f5(340282366920938463463374607431768211454, 7835279077870166791, 4294967294, 0, -1));
    println!("= {}", f6(16, -115, -2, 7, 99));
    println!("= {}", f7(18446744073709551615, 99, 7, 1, 4294967295));
    println!("= {}", f7(9210248995355299501, 7, 1, 99, 7));
    println!("= {}", f7(7, 7, 1, 7, 0));
    println!("= {}", f8(2, 7, i32::MIN));
    println!("= {}", f8(99, 4294967295, 2));
    println!("= {}", f8(209, 4294967295, -1));
    println!("= {}", f9(7, 4294967294, 0));
    println!("= {}", f9(1073741823, 2, 2));
    println!("= {}", f9(-2, 2147483647, 1073741823));
    println!("= {}", f10(2, 2085285172172829704, 2, 9223372036854775806));
    println!("= {}", f10(140, 0, 32767, 1469311640206263076));
    println!("= {}", f10(0, 2, 65534, -1));
    println!("= {}", f11(99, 2, -2));
    println!("= {}", f12(63, -1, 1073741823, -1, 1000));
    println!("= {}", f12(99, 12723, 2147483646, -5, 1));
    println!("= {}", f13(11, 1000, -970949688, i32::MIN));
    println!("= {}", f13(2, 0, -1073741824, 2147483647));
    println!("= {}", f13(99, 99, 0, -1073741824));
    println!("= {}", f14(4294967294, 4294967295, 0));
    println!("= {}", f14(2147483647, 2147483647, 0));
    println!("= {}", f14(4294967295, 193493667, 99));
    println!("= {}", f15(4294967294, -2, 254, 36));
    println!("= {}", f15(7, i16::MIN, 2, 99));
    println!("= {}", f16(7, 1, -22336, 1, 1));
    println!("= {}", f16(-1, 32767, 16383, 2, 0));
    println!("= {}", f16(-1, 2, 32767, 7, 1));
    println!("= {}", f17(7, -1, 1));
    println!("= {}", f18(0, -16384));
    println!("= {}", f18(1, -1));
    println!("= {}", f19(9223372036854775807, 1, 2147483646));
    println!("= {}", f19(920137855291492494, 9223372036854775807, i32::MIN));
    println!("= {}", f19(7, 2, 0));
    println!("= {}", f20(99, 103, 99, i64::MIN, 2));
    println!("= {}", f20(2, 0, 65534, 9223372036854775806, 7));
    println!("= {}", f21(2, -14, 2));
    println!("= {}", f22(1, 7, 4294967294));
    println!("= {}", f23(-1, 99, 32766));
    println!("= {}", f23(2147483646, 2, 4));
    println!("= {}", f23(-1073741824, 7, 1));
    println!("= {}", f24(-1, 7, 2, 4294967294, 7));
    println!("= {}", f25(99, -1, 0, 9223372036854775807));
    println!("= {}", f25(1, 7, 2, 1));
    println!("= {}", f26(7, 1, 2, 7, 7));
    println!("= {}", f26(2147483647, 1, 0, 7, 2));
    println!("= {}", f27(1, 7, 507145069, 2));
    println!("= {}", f27(1, 120563179, 1, -64));
    println!("= {}", f27(0, 2, i128::MIN, i8::MIN));
    println!("= {}", f28(2147483647, -1, 2, -2, 9223372036854775807));
    println!("= {}", f29(99, 18446744073709551615, 99, -2, 255));
    println!("= {}", f29(2147483647, 99, 99, 2147483647, 2));
    println!("= {}", f29(1261789036, 9223372036854775807, 0, -1073741824, 254));
}
