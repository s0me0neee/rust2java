use std::fmt::Debug;
use std::ops::{Add, Index, IndexMut, Mul};
use std::str::FromStr;
#[derive(Clone, Debug)]
struct Grid<T> {
    w: usize,
    h: usize,
    cells: Vec<T>,
}
impl<T: Clone + Default> Grid<T> {
    fn new(w: usize, h: usize) -> Self {
        Grid {
            w,
            h,
            cells: vec![T::default(); w * h],
        }
    }
    fn at(&self, x: usize, y: usize) -> &T {
        &self.cells[y * self.w + x]
    }
    fn set(&mut self, x: usize, y: usize, v: T) {
        let i = y * self.w + x;
        self.cells[i] = v;
    }
    fn area(&self) -> usize {
        self.w * self.h
    }
}
impl<T> Index<usize> for Grid<T> {
    type Output = T;
    fn index(&self, i: usize) -> &T {
        &self.cells[i]
    }
}
impl<T> IndexMut<usize> for Grid<T> {
    fn index_mut(&mut self, i: usize) -> &mut T {
        &mut self.cells[i]
    }
}
fn parse_all<T: FromStr>(s: &str) -> Vec<T>
where
    T::Err: Debug,
{
    s.split_whitespace().map(|x| x.parse().unwrap()).collect()
}
fn dot<T: Copy + Add<Output = T> + Mul<Output = T> + Default>(a: &[T], b: &[T]) -> T {
    let mut s = T::default();
    for i in 0..a.len() {
        s = s + a[i] * b[i];
    }
    s
}
fn pair_up<A: Clone, B: Clone>(a: &A, b: &B) -> (A, B) {
    (a.clone(), b.clone())
}
trait Shape {
    fn area(&self) -> usize;
    fn name(&self) -> String {
        format!("shape {}", self.area())
    }
}
struct Sq(usize);
struct Hex {
    side: usize,
    k: usize,
}
impl Shape for Sq {
    fn area(&self) -> usize {
        self.0 * self.0
    }
}
impl Shape for Hex {
    fn area(&self) -> usize {
        self.side * self.k
    }
}
fn total(shapes: &[Box<dyn Shape>]) -> usize {
    shapes.iter().map(|s| s.area()).sum()
}
fn biggest<'a>(shapes: &'a [Box<dyn Shape>]) -> &'a dyn Shape {
    shapes.iter().max_by_key(|s| s.area()).unwrap().as_ref()
}
fn main() {
    let mut g: Grid<usize> = Grid::new(3, 2);
    g.set(1, 1, 70_000 * 70_000);
    g[0] = 5;
    g[2] += 9;
    println!("{:?} {} {} {}", g.cells, g.at(1, 1), g.area(), g[4]);
    let v: Vec<usize> = parse_all("3 4 5");
    println!(
        "{:?} {}",
        v,
        v.iter().map(|x| x * 1_000_000_000).sum::<usize>()
    );
    println!("{}", dot(&[1usize, 2], &[3, 4]));
    let (a, b) = pair_up(&(v[0] * 2_000_000_000), &"x");
    println!("{a} {b}");
    let shapes: Vec<Box<dyn Shape>> = vec![Box::new(Sq(66_000)), Box::new(Hex { side: 9, k: 6 })];
    println!(
        "{} {} {}",
        total(&shapes),
        biggest(&shapes).name(),
        shapes[1].name()
    );
}
