use std::fmt;

trait Shape {
    fn area(&self) -> f64;
    fn name(&self) -> String;
    fn describe(&self) -> String {
        format!("{} with area {:.2}", self.name(), self.area())
    }
}

struct Circle {
    r: f64,
}

struct Rect {
    w: f64,
    h: f64,
}

impl Shape for Circle {
    fn area(&self) -> f64 {
        std::f64::consts::PI * self.r * self.r
    }
    fn name(&self) -> String {
        "circle".to_string()
    }
}

impl Shape for Rect {
    fn area(&self) -> f64 {
        self.w * self.h
    }
    fn name(&self) -> String {
        if self.w == self.h { "square".into() } else { "rect".into() }
    }
    fn describe(&self) -> String {
        format!("{}x{} {}", self.w, self.h, self.name())
    }
}

fn largest<'a>(shapes: &'a [Box<dyn Shape>]) -> Option<&'a dyn Shape> {
    let mut best: Option<&dyn Shape> = None;
    for s in shapes {
        match best {
            Some(b) if b.area() >= s.area() => {}
            _ => best = Some(s.as_ref()),
        }
    }
    best
}

fn total_area<T>(items: &[T]) -> f64
where
    T: Shape,
{
    items.iter().map(|s| s.area()).sum()
}

struct Stack<T> {
    items: Vec<T>,
}

impl<T: Clone + fmt::Display> Stack<T> {
    fn new() -> Self {
        Stack { items: Vec::new() }
    }
    fn push(&mut self, t: T) {
        self.items.push(t);
    }
    fn pop(&mut self) -> Option<T> {
        self.items.pop()
    }
    fn peek(&self) -> Option<&T> {
        self.items.last()
    }
    fn len(&self) -> usize {
        self.items.len()
    }
}

impl<T: fmt::Display> fmt::Display for Stack<T> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "[")?;
        for (i, it) in self.items.iter().enumerate() {
            if i > 0 {
                write!(f, ", ")?;
            }
            write!(f, "{}", it)?;
        }
        write!(f, "]")
    }
}

fn max_by<T, F>(items: &[T], key: F) -> Option<&T>
where
    F: Fn(&T) -> i64,
{
    let mut best: Option<&T> = None;
    for it in items {
        if best.map_or(true, |b| key(it) > key(b)) {
            best = Some(it);
        }
    }
    best
}

fn main() {
    let shapes: Vec<Box<dyn Shape>> = vec![
        Box::new(Circle { r: 1.5 }),
        Box::new(Rect { w: 3.0, h: 2.0 }),
        Box::new(Rect { w: 2.5, h: 2.5 }),
    ];
    for s in &shapes {
        println!("{}", s.describe());
    }
    if let Some(big) = largest(&shapes) {
        println!("largest: {}", big.name());
    }
    let rects = vec![Rect { w: 1.0, h: 2.0 }, Rect { w: 3.0, h: 4.0 }];
    println!("total rect area {:.1}", total_area(&rects));

    let mut st: Stack<String> = Stack::new();
    for w in "alpha beta gamma".split(' ') {
        st.push(w.to_uppercase());
    }
    println!("{} len={} peek={:?}", st, st.len(), st.peek());
    let top = st.pop();
    println!("popped {:?}, now {}", top, st);

    let words = ["pear", "fig", "banana", "kiwi"];
    println!("longest {:?}", max_by(&words, |w| w.len() as i64));
    println!("most a's {:?}", max_by(&words, |w| w.matches('a').count() as i64));
    let empty: [i32; 0] = [];
    println!("empty {:?}", max_by(&empty, |x| *x as i64));
}
