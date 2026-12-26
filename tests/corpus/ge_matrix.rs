use std::fmt::{self, Display};
use std::iter::Sum;
use std::ops::{Add, Index, IndexMut, Mul, Neg, Sub};

#[derive(Debug, Clone, Copy, PartialEq)]
struct Matrix<T, const R: usize, const C: usize> {
    data: [[T; C]; R],
}

impl<T: Copy + Default, const R: usize, const C: usize> Matrix<T, R, C> {
    fn zero() -> Self {
        Matrix { data: [[T::default(); C]; R] }
    }

    fn from_fn(f: impl Fn(usize, usize) -> T) -> Self {
        let mut m = Self::zero();
        for r in 0..R {
            for c in 0..C {
                m[(r, c)] = f(r, c);
            }
        }
        m
    }

    fn transpose(&self) -> Matrix<T, C, R> {
        Matrix::from_fn(|r, c| self.data[c][r])
    }

    fn row(&self, r: usize) -> impl Iterator<Item = T> + '_ {
        self.data[r].iter().copied()
    }

    fn map<U: Copy + Default>(&self, f: impl Fn(T) -> U) -> Matrix<U, R, C> {
        Matrix::from_fn(|r, c| f(self[(r, c)]))
    }
}

impl<T, const R: usize, const C: usize> Index<(usize, usize)> for Matrix<T, R, C> {
    type Output = T;
    fn index(&self, (r, c): (usize, usize)) -> &T {
        &self.data[r][c]
    }
}

impl<T, const R: usize, const C: usize> IndexMut<(usize, usize)> for Matrix<T, R, C> {
    fn index_mut(&mut self, (r, c): (usize, usize)) -> &mut T {
        &mut self.data[r][c]
    }
}

impl<T, const R: usize, const C: usize> Add for Matrix<T, R, C>
where
    T: Copy + Default + Add<Output = T>,
{
    type Output = Self;
    fn add(self, other: Self) -> Self {
        Self::from_fn(|r, c| self[(r, c)] + other[(r, c)])
    }
}

impl<T, const R: usize, const K: usize, const C: usize> Mul<Matrix<T, K, C>> for Matrix<T, R, K>
where
    T: Copy + Default + Mul<Output = T> + Sum<T>,
{
    type Output = Matrix<T, R, C>;
    fn mul(self, rhs: Matrix<T, K, C>) -> Matrix<T, R, C> {
        Matrix::from_fn(|r, c| (0..K).map(|k| self[(r, k)] * rhs[(k, c)]).sum())
    }
}

impl<T: Copy + Default + Neg<Output = T>, const N: usize> Neg for Matrix<T, N, N> {
    type Output = Self;
    fn neg(self) -> Self {
        self.map(|x| -x)
    }
}

impl<T: Copy + Default + PartialEq + Mul<Output = T> + Sum<T> + From<u8>, const N: usize> Matrix<T, N, N> {
    fn identity() -> Self {
        Self::from_fn(|r, c| T::from(u8::from(r == c)))
    }

    fn pow(self, mut n: u32) -> Self {
        let mut base = self;
        let mut out = Self::identity();
        while n > 0 {
            if n & 1 == 1 {
                out = out * base;
            }
            base = base * base;
            n >>= 1;
        }
        out
    }

    fn trace(&self) -> T {
        (0..N).map(|i| self[(i, i)]).sum()
    }
}

fn determinant<T>(m: &Matrix<T, 2, 2>) -> T
where
    T: Copy + Mul<Output = T> + Sub<Output = T>,
{
    m[(0, 0)] * m[(1, 1)] - m[(0, 1)] * m[(1, 0)]
}

impl<T: Display, const R: usize, const C: usize> Display for Matrix<T, R, C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, row) in self.data.iter().enumerate() {
            if i > 0 {
                writeln!(f)?;
            }
            write!(f, "[")?;
            for (j, x) in row.iter().enumerate() {
                if j > 0 {
                    write!(f, " ")?;
                }
                write!(f, "{x:>4}")?;
            }
            write!(f, "]")?;
        }
        Ok(())
    }
}

fn main() {
    let a: Matrix<i32, 2, 3> = Matrix { data: [[1, 2, 3], [4, 5, 6]] };
    let b = Matrix::<i32, 3, 2>::from_fn(|r, c| (r * 2 + c) as i32);
    println!("{a}\n{b}");
    let p = a * b;
    println!("{p}\ntrace {} det {}", p.trace(), determinant(&p));
    println!("{}", a.transpose() + b);
    println!("{}", -p);
    let fib = Matrix { data: [[1u64, 1], [1, 0]] };
    println!("{:?}", fib.pow(50).data);
    let half = a.map(|x| f64::from(x) / 2.0);
    println!("{half}");
    println!("{:?}", a.row(1).map(|x| x * x).collect::<Vec<_>>());
    println!("{}", Matrix::<i64, 3, 3>::identity() == Matrix::<i64, 3, 3>::identity().pow(9));
}
