use std::fmt::Display;
const SIZE: usize = 4;
type M22 = Grid<2, 2>;
#[derive(Debug, Clone, PartialEq)]
struct Grid<const W: usize, const H: usize> {
    cells: Vec<i32>,
}
impl<const W: usize, const H: usize> Grid<W, H> {
    fn new() -> Self {
        Self {
            cells: vec![0; W * H],
        }
    }
    fn dims() -> (usize, usize) {
        (W, H)
    }
    fn set(&mut self, x: usize, y: usize, v: i32) -> &mut Self {
        self.cells[y * W + x] = v;
        self
    }
    fn get(&self, x: usize, y: usize) -> Option<i32> {
        if x < W && y < H {
            Some(self.cells[y * W + x])
        } else {
            None
        }
    }
    fn row_sum(&self, y: usize) -> i32 {
        (0..W).map(|x| self.get(x, y).unwrap()).sum()
    }
    fn all(&self) -> Vec<i32> {
        (0..H).map(|y| self.row_sum(y)).collect()
    }
    fn flip(&self) -> Grid<H, W> {
        let mut g = Grid::<H, W>::new();
        for y in 0..H {
            for x in 0..W {
                g.set(y, x, self.get(x, y).unwrap());
            }
        }
        g
    }
}
struct Stack<T, const CAP: usize> {
    items: [Option<T>; CAP],
    len: usize,
}
impl<T: Copy + Display, const CAP: usize> Stack<T, CAP> {
    fn new() -> Self {
        Stack {
            items: [None; CAP],
            len: 0,
        }
    }
    fn push(&mut self, t: T) -> Result<(), String> {
        if self.len == CAP {
            return Err(format!("full at {CAP}: {t}"));
        }
        self.items[self.len] = Some(t);
        self.len += 1;
        Ok(())
    }
    fn pop(&mut self) -> Option<T> {
        if self.len == 0 {
            return None;
        }
        self.len -= 1;
        self.items[self.len].take()
    }
}
fn squares<const N: usize>() -> [usize; N] {
    std::array::from_fn(|i| i * i)
}
fn shadow<const N: usize>(a: [i32; N]) -> usize {
    let a: Vec<i32> = a.iter().copied().filter(|x| *x > 1).collect();
    N * 10 + a.len()
}
fn dot<const N: usize>(a: &[i32; N], b: &[i32; N]) -> i32 {
    (0..N).map(|i| a[i] * b[i]).sum()
}
fn windows<const N: usize>(v: &[i32]) -> usize {
    if N == 0 { 0 } else { count::<N>(v) }
}
fn count<const K: usize>(v: &[i32]) -> usize {
    v.windows(K)
        .filter(|w| w.iter().sum::<i32>() % 2 == 0)
        .count()
}
fn sep<const C: char>(v: &[&str]) -> String {
    v.join(&C.to_string())
}
struct Mod<const P: u64>(u64);
impl<const P: u64> Mod<P> {
    fn pow(&self, mut e: u64) -> Mod<P> {
        let mut b = self.0 % P;
        let mut r = 1;
        while e > 0 {
            if e & 1 == 1 {
                r = r * b % P;
            }
            b = b * b % P;
            e >>= 1;
        }
        Mod(r)
    }
}
impl<const P: u64> std::ops::Add for Mod<P> {
    type Output = Self;
    fn add(self, o: Self) -> Self {
        Mod((self.0 + o.0) % P)
    }
}
fn main() {
    let mut g = Grid::<3, 2>::new();
    g.set(0, 0, 1).set(2, 1, 5);
    println!("{:?} {:?} {:?}", g.get(2, 1), g.get(3, 0), g.all());
    println!(
        "{:?} {:?} {:?}",
        g.flip().cells,
        Grid::<3, 2>::dims(),
        M22::dims()
    );
    let e: M22 = M22::new();
    println!("{}", e.cells.len());
    let mut s: Stack<i32, 2> = Stack::new();
    println!(
        "{:?} {:?} {:?} {:?}",
        s.push(1),
        s.push(2),
        s.push(3),
        s.pop()
    );
    let q: [usize; 5] = squares();
    println!("{:?} {:?}", q, squares::<SIZE>());
    println!("{} {}", shadow([1, 2, 3]), dot(&[1, 2], &[3, 4]));
    println!(
        "{} {}",
        windows::<2>(&[1, 2, 4, 6]),
        windows::<{ SIZE - 1 }>(&[1, 2, 4, 6])
    );
    println!("{}", sep::<'-'>(&["a", "b"]));
    println!("{}", Mod::<7>(3).pow(100).0);
}
