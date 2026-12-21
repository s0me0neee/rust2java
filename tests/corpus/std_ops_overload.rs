use std::fmt;
use std::ops::{Add, AddAssign, Index, IndexMut, Mul, Neg, Sub};

#[derive(Debug, Clone, Copy, PartialEq)]
struct V2 {
    x: f64,
    y: f64,
}

impl Add for V2 {
    type Output = V2;
    fn add(self, o: V2) -> V2 {
        V2 { x: self.x + o.x, y: self.y + o.y }
    }
}

impl Sub for V2 {
    type Output = V2;
    fn sub(self, o: V2) -> V2 {
        V2 { x: self.x - o.x, y: self.y - o.y }
    }
}

impl Mul<f64> for V2 {
    type Output = V2;
    fn mul(self, k: f64) -> V2 {
        V2 { x: self.x * k, y: self.y * k }
    }
}

impl Neg for V2 {
    type Output = V2;
    fn neg(self) -> V2 {
        V2 { x: -self.x, y: -self.y }
    }
}

impl AddAssign for V2 {
    fn add_assign(&mut self, o: V2) {
        self.x += o.x;
        self.y += o.y;
    }
}

impl fmt::Display for V2 {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "({:.1}, {:.1})", self.x, self.y)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Money(i64);

impl Add for Money {
    type Output = Money;
    fn add(self, o: Money) -> Money {
        Money(self.0 + o.0)
    }
}

impl std::iter::Sum for Money {
    fn sum<I: Iterator<Item = Money>>(iter: I) -> Money {
        iter.fold(Money(0), |a, b| a + b)
    }
}

impl fmt::Display for Money {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "${}.{:02}", self.0 / 100, self.0 % 100)
    }
}

struct Board {
    w: usize,
    cells: Vec<char>,
}

impl Index<(usize, usize)> for Board {
    type Output = char;
    fn index(&self, (r, c): (usize, usize)) -> &char {
        &self.cells[r * self.w + c]
    }
}

impl IndexMut<(usize, usize)> for Board {
    fn index_mut(&mut self, (r, c): (usize, usize)) -> &mut char {
        &mut self.cells[r * self.w + c]
    }
}

fn main() {
    let a = V2 { x: 1.0, y: 2.0 };
    let b = V2 { x: 0.5, y: -1.5 };
    println!("{}", a + b);
    println!("{}", a - b);
    println!("{}", a * 3.0);
    println!("{}", -a);
    let mut pos = V2 { x: 0.0, y: 0.0 };
    for _ in 0..4 {
        pos += b;
    }
    println!("{pos}");
    println!("{}", (a + b) * 2.0 == V2 { x: 3.0, y: 1.0 });
    println!("{:?}", a);

    let prices = vec![Money(1999), Money(550), Money(5)];
    let total: Money = prices.iter().copied().sum();
    println!("{total}");
    println!("{}", prices.iter().max().unwrap());
    println!("{}", Money(100) < Money(99) );

    let mut board = Board { w: 3, cells: vec!['.'; 9] };
    board[(1, 1)] = 'X';
    board[(0, 2)] = 'O';
    if board[(1, 1)] == 'X' {
        board[(2, 0)] = 'X';
    }
    for r in 0..3 {
        let row: String = (0..3).map(|c| board[(r, c)]).collect();
        println!("{row}");
    }
}
