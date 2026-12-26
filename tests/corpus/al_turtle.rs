use std::collections::HashMap;
use std::ops::{Add, AddAssign};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
struct Vec2 {
    x: i32,
    y: i32,
}

impl Add for Vec2 {
    type Output = Vec2;
    fn add(self, o: Vec2) -> Vec2 {
        Vec2 { x: self.x + o.x, y: self.y + o.y }
    }
}

impl AddAssign for Vec2 {
    fn add_assign(&mut self, o: Vec2) {
        *self = *self + o;
    }
}

impl Vec2 {
    fn left(self) -> Vec2 {
        Vec2 { x: self.y, y: -self.x }
    }
    fn right(self) -> Vec2 {
        Vec2 { x: -self.y, y: self.x }
    }
}

struct LSystem {
    axiom: String,
    rules: HashMap<char, String>,
}

impl LSystem {
    fn new(axiom: &str, rules: &[(char, &str)]) -> Self {
        LSystem { axiom: axiom.to_string(), rules: rules.iter().map(|&(c, s)| (c, s.to_string())).collect() }
    }

    fn step(&self, s: &str) -> String {
        s.chars()
            .map(|c| self.rules.get(&c).map_or_else(|| c.to_string(), |r| r.clone()))
            .collect()
    }

    fn iterate(&self) -> impl Iterator<Item = String> + '_ {
        let mut current = self.axiom.clone();
        std::iter::from_fn(move || {
            let next = self.step(&current);
            Some(std::mem::replace(&mut current, next))
        })
    }
}

#[derive(Default)]
struct Canvas {
    marks: HashMap<Vec2, char>,
}

#[derive(Clone, Copy)]
struct Turtle {
    pos: Vec2,
    dir: Vec2,
}

impl Canvas {
    fn draw(program: &str) -> Canvas {
        let mut canvas = Canvas::default();
        let mut t = Turtle { pos: Vec2::default(), dir: Vec2 { x: 1, y: 0 } };
        let mut stack: Vec<Turtle> = Vec::new();
        for c in program.chars() {
            match c {
                'F' | 'G' => {
                    let line = if t.dir.x != 0 { '-' } else { '|' };
                    t.pos += t.dir;
                    canvas.marks.entry(t.pos).or_insert(line);
                    t.pos += t.dir;
                    canvas.marks.insert(t.pos, '+');
                }
                '+' => t.dir = t.dir.left(),
                '-' => t.dir = t.dir.right(),
                '[' => stack.push(t),
                ']' => t = stack.pop().unwrap_or(t),
                _ => (),
            }
        }
        canvas
    }

    fn bounds(&self) -> Option<(Vec2, Vec2)> {
        let xs = || self.marks.keys().map(|p| p.x);
        let ys = || self.marks.keys().map(|p| p.y);
        Some((Vec2 { x: xs().min()?, y: ys().min()? }, Vec2 { x: xs().max()?, y: ys().max()? }))
    }
}

impl ToString for Canvas {
    fn to_string(&self) -> String {
        let Some((lo, hi)) = self.bounds() else { return String::from("(empty)") };
        let mut out = String::new();
        for y in lo.y..=hi.y {
            let row: String = (lo.x..=hi.x).map(|x| self.marks.get(&Vec2 { x, y }).copied().unwrap_or(' ')).collect();
            out.push_str(row.trim_end());
            out.push('\n');
        }
        out
    }
}

fn main() {
    let algae = LSystem::new("A", &[('A', "AB"), ('B', "A")]);
    for (i, s) in algae.iterate().take(6).enumerate() {
        println!("{i}: {s} ({})", s.len());
    }
    let lengths: Vec<usize> = algae.iterate().map(|s| s.len()).take_while(|&n| n < 100).collect();
    println!("{lengths:?}");
    let dragon = LSystem::new("F", &[('F', "F+G"), ('G', "F-G")]);
    let program = dragon.iterate().nth(5).unwrap();
    println!("{program}");
    print!("{}", Canvas::draw(&program).to_string());
    println!("--");
    print!("{}", Canvas::draw("FF[+FF]F[-F]F").to_string());
    println!("{}", Canvas::draw("+-+").to_string());
    let hilbert = LSystem::new("X", &[('X', "+YF-XFX-FY+"), ('Y', "-XF+YFY+FX-")]);
    let c = Canvas::draw(&hilbert.iterate().nth(3).unwrap());
    println!("{:?} {}", c.bounds(), c.marks.len());
    print!("{}", c.to_string());
}
