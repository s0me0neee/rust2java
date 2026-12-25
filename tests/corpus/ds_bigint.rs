use std::cmp::Ordering;
use std::fmt;
use std::iter::repeat;
use std::ops::{Add, AddAssign, Mul, Rem, Shl, Sub};

/// Little-endian base 10^9 limbs.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
struct BigUint {
    limbs: Vec<u32>,
}

const BASE: u64 = 1_000_000_000;

impl BigUint {
    fn zero() -> Self {
        BigUint { limbs: Vec::new() }
    }

    fn trim(mut self) -> Self {
        while let Some(0) = self.limbs.last() {
            self.limbs.pop();
        }
        self
    }

    fn mul_small(&mut self, m: u32) {
        let mut carry = 0u64;
        for limb in self.limbs.iter_mut() {
            let v = *limb as u64 * m as u64 + carry;
            *limb = (v % BASE) as u32;
            carry = v / BASE;
        }
        if carry > 0 {
            self.limbs.push(carry as u32);
        }
    }

    fn div_small(&self, d: u32) -> (BigUint, u32) {
        let mut rem = 0u64;
        let mut limbs = vec![0; self.limbs.len()];
        for (q, &limb) in limbs.iter_mut().zip(&self.limbs).rev() {
            let cur = rem * BASE + u64::from(limb);
            *q = (cur / d as u64) as u32;
            rem = cur % d as u64;
        }
        (BigUint { limbs }.trim(), rem as u32)
    }

    fn pow(&self, exp: u32) -> BigUint {
        match exp {
            0 => BigUint::from(1),
            e if e % 2 == 0 => {
                let half = self.pow(e / 2);
                &half * &half
            }
            e => &self.pow(e - 1) * self,
        }
    }

    fn digit_sum(&self) -> u32 {
        self.to_string().chars().filter_map(|c| c.to_digit(10)).sum()
    }

    fn is_even(&self) -> bool {
        self.limbs.first().map_or(true, |l| l % 2 == 0)
    }
}

impl From<u64> for BigUint {
    fn from(mut n: u64) -> Self {
        let mut limbs = vec![];
        while n > 0 {
            limbs.push((n % BASE) as u32);
            n /= BASE;
        }
        BigUint { limbs }
    }
}

impl std::str::FromStr for BigUint {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        if let Some(bad) = s.chars().find(|c| !c.is_ascii_digit()) {
            return Err(format!("invalid digit {bad:?}"));
        }
        let limbs = s
            .as_bytes()
            .rchunks(9)
            .map(|chunk| chunk.iter().fold(0, |n, b| n * 10 + (b - b'0') as u32))
            .collect();
        Ok(BigUint { limbs }.trim())
    }
}

impl<'a> Add<&'a BigUint> for &BigUint {
    type Output = BigUint;
    fn add(self, rhs: &'a BigUint) -> BigUint {
        let n = self.limbs.len().max(rhs.limbs.len());
        let a = self.limbs.iter().chain(repeat(&0));
        let b = rhs.limbs.iter().chain(repeat(&0));
        let mut carry = 0;
        let mut limbs: Vec<u32> = a
            .zip(b)
            .take(n)
            .map(|(&x, &y)| {
                let sum = x + y + carry;
                carry = sum / BASE as u32;
                sum % BASE as u32
            })
            .collect();
        if carry != 0 {
            limbs.push(carry);
        }
        BigUint { limbs }
    }
}

impl AddAssign<u32> for BigUint {
    fn add_assign(&mut self, n: u32) {
        *self = &*self + &BigUint::from(n as u64);
    }
}

impl Sub for &BigUint {
    type Output = BigUint;
    fn sub(self, rhs: Self) -> BigUint {
        debug_assert!(*self >= *rhs);
        let mut borrow = 0i64;
        let mut limbs = Vec::with_capacity(self.limbs.len());
        for i in 0..self.limbs.len() {
            let mut d = self.limbs[i] as i64 - borrow - rhs.limbs.get(i).copied().unwrap_or(0) as i64;
            borrow = if d < 0 {
                d += BASE as i64;
                1
            } else {
                0
            };
            limbs.push(d as u32);
        }
        BigUint { limbs }.trim()
    }
}

impl Mul for &BigUint {
    type Output = BigUint;
    fn mul(self, rhs: Self) -> BigUint {
        let mut acc = vec![0u64; self.limbs.len() + rhs.limbs.len() + 1];
        for (i, &a) in self.limbs.iter().enumerate() {
            let mut carry = 0;
            for (j, &b) in rhs.limbs.iter().enumerate() {
                let cur = acc[i + j] + a as u64 * b as u64 + carry;
                acc[i + j] = cur % BASE;
                carry = cur / BASE;
            }
            acc[i + rhs.limbs.len()] += carry;
        }
        BigUint { limbs: acc.into_iter().map(|x| x as u32).collect() }.trim()
    }
}

impl Rem<u32> for &BigUint {
    type Output = u32;
    fn rem(self, d: u32) -> u32 {
        self.div_small(d).1
    }
}

impl Shl<u32> for BigUint {
    type Output = BigUint;
    fn shl(mut self, bits: u32) -> BigUint {
        for _ in 0..bits {
            self.mul_small(2);
        }
        self
    }
}

impl PartialOrd for BigUint {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for BigUint {
    fn cmp(&self, other: &Self) -> Ordering {
        self.limbs.len().cmp(&other.limbs.len()).then_with(|| self.limbs.iter().rev().cmp(other.limbs.iter().rev()))
    }
}

impl fmt::Display for BigUint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut limbs = self.limbs.iter().rev();
        let mut text = match limbs.next() {
            Some(top) => top.to_string(),
            None => return f.pad_integral(true, "", "0"),
        };
        for l in limbs {
            text += &format!("{l:09}");
        }
        f.pad_integral(true, "", &text)
    }
}

fn main() {
    let mut fact = BigUint::from(1);
    for i in 1..=30 {
        fact.mul_small(i);
    }
    println!("30! = {fact}");
    println!("digits {} sum {}", fact.to_string().len(), fact.digit_sum());
    let (mut a, mut b) = (BigUint::zero(), BigUint::from(1));
    for _ in 0..150 {
        let next = &a + &b;
        a = std::mem::replace(&mut b, next);
    }
    println!("fib(150) = {a} even={}", a.is_even());
    println!("2^100 = {}", BigUint::from(2).pow(100));
    println!("{}", BigUint::from(1) << 100 == BigUint::from(2).pow(100));
    let x: BigUint = "123456789012345678901234567890".parse().unwrap();
    let y = "987654321098765432109876543210".parse::<BigUint>().unwrap();
    println!("{} {}", &x * &y, &y - &x);
    println!("{:?} {:?}", x.cmp(&y), y.partial_cmp(&x));
    let (q, r) = y.div_small(97);
    println!("{q} rem {r} / {}", &y % 97);
    let mut back = q.clone();
    back.mul_small(97);
    back += r;
    println!("{}", back == y);
    println!("[{:>40}] [{:<12}] [{:012}]", x, BigUint::from(42), BigUint::from(42));
    println!("{:?} {:?}", "12a".parse::<BigUint>(), "000".parse::<BigUint>().map(|z| z.to_string()));
    let max = [x, y, fact].into_iter().max().unwrap();
    println!("{}", max.limbs.len());
}
