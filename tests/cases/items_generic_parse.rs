// `parse()` into a type parameter: each caller hands down the parser for its concrete type.
use std::fmt::Debug;
use std::io::{self, BufRead};
use std::str::FromStr;

struct Scanner<R> {
    reader: R,
    buffer: Vec<String>,
}

impl<R: BufRead> Scanner<R> {
    fn next<T: FromStr>(&mut self) -> T {
        loop {
            if let Some(token) = self.buffer.pop() {
                return token.parse().ok().expect("parse failed");
            }
            let mut line = String::new();
            self.reader.read_line(&mut line).expect("read failed");
            self.buffer = line.split_whitespace().rev().map(String::from).collect();
        }
    }

    fn vec<T: FromStr>(&mut self, n: usize) -> Vec<T> {
        (0..n).map(|_| self.next()).collect()
    }
}

fn parse_all<T>(s: &str) -> Vec<T>
where
    T: FromStr,
    T::Err: Debug,
{
    s.split(',').map(|x| x.trim().parse().unwrap()).collect()
}

fn first_ok<T: FromStr + Default>(words: &[&str]) -> T {
    words.iter().find_map(|w| w.parse::<T>().ok()).unwrap_or_default()
}

fn checked<T: FromStr>(s: &str) -> Result<T, T::Err> {
    T::from_str(s)
}

fn main() {
    let stdin = io::stdin();
    let mut sc = Scanner { reader: stdin.lock(), buffer: Vec::new() };
    let n: usize = sc.next();
    let a: Vec<i64> = sc.vec(n);
    let f = sc.next::<f64>();
    let w: String = sc.next();
    let c: char = sc.next();
    let b = sc.next::<bool>();
    let u: u8 = sc.next();
    println!("{n} {:?} {f} {w} {c} {b} {u}", a);
    let xs: Vec<u32> = parse_all("1, 2,3");
    let ys = parse_all::<f32>("0.5,2");
    println!("{:?} {:?}", xs, ys);
    let k: i32 = first_ok(&["x", "-4", "5"]);
    let z: u16 = first_ok(&["no"]);
    println!("{k} {z}");
    println!("{:?} {}", checked::<i8>("12"), checked::<i8>("300").is_err());
}
