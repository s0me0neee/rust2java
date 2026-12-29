#![allow(arithmetic_overflow, overflowing_literals)]
use std::fmt;
use std::ops::{Add, AddAssign, Index, Mul};
use std::str::FromStr;
trait Unit {
    const SIZE: usize;
    const N: usize = 4;
    fn bytes(&self, n: usize) -> usize {
        n * Self::SIZE
    }
    fn total() -> usize {
        Self::SIZE * Self::N
    }
}
struct Kb;
struct Gb;
impl Unit for Kb {
    const SIZE: usize = 1024;
}
impl Unit for Gb {
    const SIZE: usize = 1 << 30;
    const N: usize = 9;
}
#[derive(Debug, Clone, Copy, PartialEq)]
struct Dim {
    w: usize,
    h: usize,
}
impl Mul for Dim {
    type Output = usize;
    fn mul(self, o: Dim) -> usize {
        self.w * o.w * self.h * o.h
    }
}
impl Mul<usize> for Dim {
    type Output = Dim;
    fn mul(self, k: usize) -> Dim {
        Dim {
            w: self.w * k,
            h: self.h * k,
        }
    }
}
impl Add<usize> for Dim {
    type Output = usize;
    fn add(self, k: usize) -> usize {
        self.w * self.h + k
    }
}
impl AddAssign<usize> for Dim {
    fn add_assign(&mut self, k: usize) {
        self.w += k;
    }
}
impl From<Dim> for usize {
    fn from(d: Dim) -> usize {
        d.w * d.h
    }
}
impl From<usize> for Dim {
    fn from(n: usize) -> Dim {
        Dim { w: n, h: n }
    }
}
impl FromStr for Dim {
    type Err = String;
    fn from_str(s: &str) -> Result<Dim, String> {
        let (a, b) = s.split_once('x').ok_or("bad")?;
        Ok(Dim {
            w: a.parse().map_err(|_| "w")?,
            h: b.parse().map_err(|_| "h")?,
        })
    }
}
trait Area {
    fn area(&self) -> usize;
    fn scaled(&self, k: usize) -> usize {
        self.area() * k
    }
}
impl Area for Dim {
    fn area(&self) -> usize {
        self.w * self.h
    }
}
fn sum<T: Area>(xs: &[T]) -> usize {
    xs.iter().map(|x| x.area()).sum()
}
impl fmt::Display for Dim {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}", self.w * self.h)
    }
}
struct Tab(Vec<usize>);
impl Index<usize> for Tab {
    type Output = usize;
    fn index(&self, i: usize) -> &usize {
        &self.0[i]
    }
}
fn main() {
    println!(
        "{} {} {} {}",
        Kb.bytes(5_000_000),
        Gb.bytes(3),
        Kb::total(),
        Gb::total()
    );
    let d = Dim {
        w: 60_000,
        h: 7_000,
    };
    println!("{} {} {} {}", d * d, d + 5, usize::from(d), d);
    let e = d * 100_000;
    println!("{e:?}");
    let mut f = Dim::from(100_000);
    f += 3_000_000_000;
    println!("{f:?} {}", f.area());
    let g: Dim = "70000x80000".parse().unwrap();
    println!("{} {} {}", g.area(), g.scaled(3), sum(&[d, g]));
    let t = Tab(vec![5, 50_000 * 50_000]);
    println!("{} {}", t[1], t[0]);
    let b: Vec<Box<dyn Area>> = vec![Box::new(d), Box::new(g)];
    println!("{}", b.iter().map(|x| x.scaled(2)).sum::<usize>());
}
