#[derive(Debug, Clone, Copy, PartialEq)]
struct Matrix<const R: usize, const C: usize> {
    d: [[i32; C]; R],
}
impl<const R: usize, const C: usize> Matrix<R, C> {
    fn zero() -> Self {
        Matrix { d: [[0; C]; R] }
    }
    fn from_fn(f: impl Fn(usize, usize) -> i32) -> Self {
        let mut m = Self::zero();
        for r in 0..R {
            for c in 0..C {
                m.d[r][c] = f(r, c);
            }
        }
        m
    }
    fn size(&self) -> usize {
        R * C
    }
    fn mul<const K: usize>(&self, o: &Matrix<C, K>) -> Matrix<R, K> {
        let mut out = Matrix::<R, K>::zero();
        for i in 0..R {
            for j in 0..K {
                for k in 0..C {
                    out.d[i][j] += self.d[i][k] * o.d[k][j];
                }
            }
        }
        out
    }
    fn transpose(&self) -> Matrix<C, R> {
        Matrix::from_fn(|r, c| self.d[c][r])
    }
}
struct Ring<T, const N: usize> {
    buf: Vec<T>,
    next: usize,
}
impl<T: Copy + Default, const N: usize> Ring<T, N> {
    fn new() -> Self {
        Ring {
            buf: vec![T::default(); N],
            next: 0,
        }
    }
    fn push(&mut self, t: T) {
        self.buf[self.next % N] = t;
        self.next += 1;
    }
    fn cap(&self) -> usize {
        N
    }
}
fn chunk_sum<const N: usize>(v: &[i32]) -> Vec<i32> {
    v.chunks(N).map(|c| c.iter().sum()).collect()
}
fn total<const N: usize>(a: [i32; N]) -> i32 {
    let mut s = 0;
    for i in 0..N {
        s += a[i];
    }
    s
}
fn label<const LOUD: bool>(s: &str) -> String {
    if LOUD {
        s.to_uppercase()
    } else {
        s.to_string()
    }
}
fn main() {
    let a = Matrix::<2, 3>::from_fn(|r, c| (r * 3 + c) as i32);
    let b = a.transpose();
    let p = a.mul(&b);
    println!("{:?} {} {}", p.d, a.size(), b.size());
    let z: Matrix<2, 2> = Matrix::zero();
    println!("{}", z == Matrix::<2, 2>::zero());
    let mut r: Ring<i32, 3> = Ring::new();
    for i in 1..=5 {
        r.push(i);
    }
    println!("{:?} {}", r.buf, r.cap());
    println!(
        "{:?} {:?}",
        chunk_sum::<2>(&[1, 2, 3, 4, 5]),
        chunk_sum::<3>(&[1, 2, 3, 4])
    );
    println!("{} {}", total([1, 2, 3]), total([5; 4]));
    println!("{} {}", label::<true>("hi"), label::<false>("Hi"));
}
