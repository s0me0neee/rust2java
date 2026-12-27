use std::collections::HashMap;
use std::ops::{Add, AddAssign, Mul, Sub};
trait Reducer {
    type Out;
    const START: usize;
    fn step(&mut self, x: usize);
    fn done(self) -> Self::Out;
}
struct SumSq(usize);
struct Text(String, usize);
impl Reducer for SumSq {
    type Out = usize;
    const START: usize = 10;
    fn step(&mut self, x: usize) {
        self.0 += x * x;
    }
    fn done(self) -> usize {
        self.0 + Self::START
    }
}
impl Reducer for Text {
    type Out = String;
    const START: usize = 1;
    fn step(&mut self, x: usize) {
        self.0.push_str(&x.to_string());
        self.1 += x;
    }
    fn done(self) -> String {
        format!("{}#{}", self.0, self.1 * Self::START)
    }
}
fn run<R: Reducer>(mut r: R, xs: &[usize]) -> R::Out {
    for &x in xs {
        r.step(x);
    }
    r.done()
}
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct P {
    x: isize,
    y: isize,
}
impl Add for P {
    type Output = P;
    fn add(self, o: P) -> P {
        P {
            x: self.x + o.x,
            y: self.y + o.y,
        }
    }
}
impl Sub for P {
    type Output = P;
    fn sub(self, o: P) -> P {
        P {
            x: self.x - o.x,
            y: self.y - o.y,
        }
    }
}
impl Mul<isize> for P {
    type Output = P;
    fn mul(self, k: isize) -> P {
        P {
            x: self.x * k,
            y: self.y * k,
        }
    }
}
impl AddAssign for P {
    fn add_assign(&mut self, o: P) {
        self.x += o.x;
        self.y += o.y;
    }
}
impl P {
    fn cross(self, o: P) -> isize {
        self.x * o.y - self.y * o.x
    }
    fn norm(self) -> isize {
        self.x.abs().max(self.y.abs())
    }
}
fn area2(ps: &[P]) -> isize {
    let mut s = 0;
    for i in 0..ps.len() {
        s += ps[i].cross(ps[(i + 1) % ps.len()]);
    }
    s.abs()
}
struct Cache<F: Fn(usize) -> usize> {
    f: F,
    seen: HashMap<usize, usize>,
    hits: usize,
}
impl<F: Fn(usize) -> usize> Cache<F> {
    fn new(f: F) -> Self {
        Cache {
            f,
            seen: HashMap::new(),
            hits: 0,
        }
    }
    fn get(&mut self, k: usize) -> usize {
        if let Some(v) = self.seen.get(&k) {
            self.hits += 1;
            return *v;
        }
        let v = (self.f)(k);
        self.seen.insert(k, v);
        v
    }
}
mod geo {
    pub const SCALE: usize = 100_000;
    pub fn cells(w: usize, h: usize) -> usize {
        w * SCALE * (h * SCALE)
    }
    pub struct Tile {
        pub id: usize,
        pub cost: usize,
    }
    impl Tile {
        pub fn all(n: usize) -> Vec<Tile> {
            (0..n)
                .map(|id| Tile {
                    id,
                    cost: id * id * 1_000_000_000,
                })
                .collect()
        }
    }
}
fn main() {
    println!(
        "{} {}",
        run(SumSq(0), &[70_000, 80_000]),
        run(Text(String::new(), 0), &[1, 2])
    );
    let sq = [
        P { x: 0, y: 0 },
        P { x: 60_000, y: 0 },
        P {
            x: 60_000,
            y: 60_000,
        },
        P { x: 0, y: 60_000 },
    ];
    println!(
        "{} {:?} {}",
        area2(&sq),
        (sq[2] - sq[1]) * -3,
        (sq[1] * 4 + sq[3]).norm()
    );
    let mut acc = P::default();
    for p in sq {
        acc += p;
    }
    println!("{acc:?}");
    let mut c = Cache::new(|n| n * n * n);
    println!("{} {} {}", c.get(2_000), c.get(2_000), c.hits);
    println!("{}", geo::cells(3, 4));
    let ts = geo::Tile::all(4);
    let top = ts.iter().max_by_key(|t| t.cost).unwrap();
    println!("{} {} {}", top.id, top.cost, ts[top.id].cost / 7);
    let mut lo = 0isize;
    let mut hi = 10_000_000_000isize;
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        if mid * 3 >= 20_000_000_000 {
            hi = mid;
        } else {
            lo = mid + 1;
        }
    }
    println!("{lo}");
    let d = 5isize - 9;
    println!("{} {} {}", d, d * 3_000_000_000, (d * d) as usize);
}
