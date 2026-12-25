use std::fmt;
use std::iter::Sum;
use std::ops::{Add, AddAssign, Mul, Neg, Sub};
const MOD: u64 = 1_000_000_007;
type Mint = ModInt<MOD>;
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct ModInt<const P: u64>(u64);
impl<const P: u64> ModInt<P> {
    fn new(x: u64) -> Self {
        Self(x % P)
    }
    fn pow(self, mut e: u64) -> Self {
        let mut b = self;
        let mut r = Self::new(1);
        while e > 0 {
            if e & 1 == 1 {
                r = r * b;
            }
            b = b * b;
            e >>= 1;
        }
        r
    }
    fn inv(self) -> Self {
        self.pow(P - 2)
    }
}
impl<const P: u64> Add for ModInt<P> {
    type Output = Self;
    fn add(self, o: Self) -> Self {
        Self::new(self.0 + o.0)
    }
}
impl<const P: u64> Sub for ModInt<P> {
    type Output = Self;
    fn sub(self, o: Self) -> Self {
        Self::new(self.0 + P - o.0)
    }
}
impl<const P: u64> Mul for ModInt<P> {
    type Output = Self;
    fn mul(self, o: Self) -> Self {
        Self::new(self.0 * o.0)
    }
}
impl<const P: u64> Neg for ModInt<P> {
    type Output = Self;
    fn neg(self) -> Self {
        Self::new(P - self.0)
    }
}
impl<const P: u64> AddAssign for ModInt<P> {
    fn add_assign(&mut self, o: Self) {
        *self = *self + o;
    }
}
impl<const P: u64> From<u64> for ModInt<P> {
    fn from(x: u64) -> Self {
        Self::new(x)
    }
}
impl<const P: u64> fmt::Display for ModInt<P> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{} mod {}", self.0, P)
    }
}
fn fact<const P: u64>(n: u64) -> ModInt<P> {
    (1..=n).fold(ModInt::new(1), |a, b| a * ModInt::new(b))
}
trait Area {
    fn area(&self) -> usize;
    fn name(&self) -> String {
        format!("area {}", self.area())
    }
}
struct Board<const W: usize, const H: usize> {
    used: usize,
}
impl<const W: usize, const H: usize> Area for Board<W, H> {
    fn area(&self) -> usize {
        W * H - self.used
    }
}
#[derive(Debug, Clone, PartialEq)]
struct Buf<T, const N: usize> {
    items: Vec<T>,
}
impl<T: Clone, const N: usize> Buf<T, N> {
    fn with(items: Vec<T>) -> Option<Self> {
        if items.len() <= N {
            Some(Buf { items })
        } else {
            None
        }
    }
    fn free(&self) -> usize {
        N - self.items.len()
    }
    fn map<U>(&self, f: impl Fn(&T) -> U) -> Buf<U, N> {
        Buf {
            items: self.items.iter().map(f).collect(),
        }
    }
    fn joined<const M: usize>(&self, o: &Buf<T, M>) -> (Vec<T>, usize) {
        let mut v = self.items.clone();
        v.extend(o.items.iter().cloned());
        (v, N + M)
    }
}
fn total<const N: usize>(bs: &[Buf<i32, N>]) -> usize {
    bs.iter().map(|b| b.free()).sum()
}
fn main() {
    let a = Mint::new(5);
    let b: Mint = 7.into();
    let c = Mint::from(MOD + 3);
    println!("{} {} {:?}", a + b, a - b, c);
    println!("{} {}", a.pow(20), a.inv() * a);
    let mut s = ModInt::<13>::new(20);
    s += ModInt::new(9);
    println!("{} {}", s, -s);
    println!("{} {}", fact::<97>(10), fact::<MOD>(20).0);
    let b = Board::<4, 3> { used: 2 };
    println!("{} {}", b.area(), b.name());
    let dy: Vec<Box<dyn Area>> = vec![Box::new(b), Box::new(Board::<1, 1> { used: 0 })];
    println!("{}", dy.iter().map(|x| x.area()).sum::<usize>());
    let u: Buf<i32, 4> = Buf::with(vec![1, 2]).unwrap();
    let w = u.map(|x| x * 2);
    println!(
        "{:?} {} {} {}",
        w,
        w.free(),
        w == u,
        Buf::<i32, 1>::with(vec![1, 2]).is_none()
    );
    println!(
        "{:?} {}",
        u.joined(&Buf::<i32, 7>::with(vec![9]).unwrap()),
        total(&[u.clone(), w])
    );
}
