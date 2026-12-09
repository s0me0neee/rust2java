// Gaps found by the full corpus run and the contest-reader edges.
use std::io::{self, BufRead};
use std::str::FromStr;

struct Input<R> {
    r: R,
}

impl<R: BufRead> Input<R> {
    fn all(self) -> Vec<String> {
        self.r.lines().map(|l| l.unwrap()).collect()
    }
}

#[derive(Debug)]
struct P {
    x: i32,
    y: i32,
}

impl FromStr for P {
    type Err = String;
    fn from_str(s: &str) -> Result<P, String> {
        let (a, b) = s.split_once(',').ok_or("no comma")?;
        Ok(P { x: a.parse().map_err(|_| "x")?, y: b.parse().map_err(|_| "y")? })
    }
}

fn all<T: FromStr>(s: &str) -> Vec<T>
where
    T::Err: std::fmt::Debug,
{
    s.split(' ').map(|w| w.parse().unwrap()).collect()
}

fn try_one<T: FromStr>(s: &str) -> Option<T> {
    s.parse().ok()
}

// `T::default()` inside a macro, and Display of a generic float.
fn grid<T: Default + Clone + std::fmt::Display>(n: usize, fill: Option<T>) -> Vec<String> {
    let cells = vec![fill.unwrap_or(T::default()); n];
    cells.iter().map(|c| c.to_string()).collect()
}

fn main() {
    let lines = Input { r: io::stdin().lock() }.all();
    println!("{} {:?}", lines.len(), lines);

    let ps: Vec<P> = all("1,2 3,4");
    let bad: Option<P> = try_one("5");
    let n: Option<u8> = try_one("7");
    println!("{:?} {:?} {:?}", ps, bad, n);

    let mut it = "1 2 3 x 4 5 6".split(' ');
    let head: Vec<&str> = it.by_ref().take_while(|s| *s != "x").collect();
    let k: i32 = it.next().unwrap().parse().unwrap();
    let rest: i32 = it.by_ref().map(|s| s.parse::<i32>().unwrap()).sum();
    let mut v = vec![10, 20, 30, 40, 50].into_iter();
    let skipped: Vec<i32> = v.by_ref().skip(1).take(2).collect();
    let left: Vec<i32> = v.collect();
    println!("{:?} {k} {rest} {:?} {:?}", head, skipped, left);

    println!("{:?} {:?} {:?}", grid::<f64>(2, None), grid(3, Some(2.5)), grid::<i64>(1, Some(7)));
}
