use std::fmt::{self, Display};
use std::ops::{Add, Mul};

#[derive(Clone, Debug, PartialEq)]
struct Matrix<T> {
    rows: usize,
    cols: usize,
    cells: Vec<T>,
}

impl<T> Matrix<T>
where
    T: Copy + Default + Add<Output = T> + Mul<Output = T>,
{
    fn new(rows: usize, cols: usize) -> Self {
        Matrix { rows, cols, cells: vec![T::default(); rows * cols] }
    }

    fn from_vec(rows: usize, cols: usize, cells: Vec<T>) -> Option<Self> {
        if cells.len() == rows * cols { Some(Matrix { rows, cols, cells }) } else { None }
    }

    fn get(&self, r: usize, c: usize) -> T {
        self.cells[r * self.cols + c]
    }

    fn set(&mut self, r: usize, c: usize, v: T) {
        self.cells[r * self.cols + c] = v;
    }

    fn mul(&self, other: &Matrix<T>) -> Option<Matrix<T>> {
        if self.cols != other.rows {
            return None;
        }
        let mut out = Matrix::new(self.rows, other.cols);
        for i in 0..self.rows {
            for j in 0..other.cols {
                let mut acc = T::default();
                for k in 0..self.cols {
                    acc = acc + self.get(i, k) * other.get(k, j);
                }
                out.set(i, j, acc);
            }
        }
        Some(out)
    }

    fn map<U, F: Fn(T) -> U>(&self, f: F) -> Matrix<U> {
        Matrix { rows: self.rows, cols: self.cols, cells: self.cells.iter().map(|&x| f(x)).collect() }
    }
}

impl<T: Copy + Add<Output = T>> Add for Matrix<T> {
    type Output = Matrix<T>;
    fn add(self, other: Matrix<T>) -> Matrix<T> {
        let cells = self.cells.iter().zip(other.cells.iter()).map(|(&a, &b)| a + b).collect();
        Matrix { rows: self.rows, cols: self.cols, cells }
    }
}

impl<T: Display> Display for Matrix<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for r in 0..self.rows {
            let row: Vec<String> = self.cells[r * self.cols..(r + 1) * self.cols].iter().map(|v| v.to_string()).collect();
            writeln!(f, "[{}]", row.join(" "))?;
        }
        Ok(())
    }
}

fn main() {
    let a = Matrix::from_vec(2, 3, vec![1, 2, 3, 4, 5, 6]).unwrap();
    let b = Matrix::from_vec(3, 2, vec![7, 8, 9, 10, 11, 12]).unwrap();
    print!("{}", a.mul(&b).unwrap());
    println!("{:?}", a.mul(&a).is_none());
    let f = Matrix::from_vec(2, 2, vec![0.5, 1.5, 2.0, -1.0]).unwrap();
    print!("{}", f.clone() + f.clone());
    let halves = a.map(|x| x as f64 / 2.0);
    print!("{}", halves);
    let labels = a.map(|x| if x % 2 == 0 { "even" } else { "odd" });
    print!("{}", labels);
    println!("{}", Matrix::<i64>::from_vec(2, 2, vec![1, 2, 3]).is_none());
    let id: Matrix<i32> = Matrix::new(2, 2);
    println!("{:?}", id);
}
