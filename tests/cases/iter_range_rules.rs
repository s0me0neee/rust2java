use std::collections::HashMap;
use std::ops::{Range, RangeInclusive};
#[derive(Debug, Clone, PartialEq)]
struct Rule {
    name: String,
    spans: Vec<RangeInclusive<i32>>,
}
impl Rule {
    fn ok(&self, v: i32) -> bool {
        self.spans.iter().any(|s| s.contains(&v))
    }
}
fn chunks(n: usize, k: usize) -> Vec<Range<usize>> {
    (0..n).step_by(k).map(|s| s..(s + k).min(n)).collect()
}
fn random(lo_hi: Range<f64>, t: f64) -> f64 {
    lo_hi.start + (lo_hi.end - lo_hi.start) * t
}
fn main() {
    let r = Rule {
        name: "row".into(),
        spans: vec![1..=3, 7..=9],
    };
    println!("{} {} {}", r.ok(2), r.ok(5), r.name);
    println!("{:?}", r);
    let data = [1, 2, 3, 4, 5, 6, 7];
    for c in chunks(data.len(), 3) {
        println!("{:?} {}", c, data[c.clone()].iter().sum::<i32>());
    }
    let mut m: HashMap<&str, Range<usize>> = HashMap::new();
    m.insert("a", 2..4);
    if let Some(r) = m.get("a") {
        println!("{:?}", &data[r.clone()]);
    }
    println!("{:.2}", random(2.0..4.0, 0.25));
    let bounds = (0..3, 5..=6);
    println!("{} {}", bounds.0.contains(&2), bounds.1.contains(&7));
    let letters = 'a'..='e';
    println!("{}", letters.clone().rev().collect::<String>());
    println!("{}", letters.contains(&'z'));
    let (lo, hi) = (2, 6);
    let w = lo..hi;
    println!("{} {}", w.start, w.end);
    let total: usize = w.map(|x: usize| x * 2).sum();
    println!("{total}");
    match 5 {
        x if (1..=5).contains(&x) => println!("in"),
        _ => println!("out"),
    }
}
