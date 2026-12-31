use std::ops::{Range, RangeInclusive};
struct Span {
    bytes: Range<usize>,
    line: u32,
}
fn parse(s: &str) -> Option<RangeInclusive<u64>> {
    let (a, b) = s.split_once('-')?;
    Some(a.parse().ok()?..=b.parse().ok()?)
}
fn width(r: &Range<i32>) -> i32 {
    r.end - r.start
}
fn total(r: Range<i32>) -> i32 {
    r.map(|x| x * x).sum()
}
fn main() {
    let fresh: Vec<RangeInclusive<u64>> = "3-5 10-14 16-20 12-18"
        .split(' ')
        .filter_map(parse)
        .collect();
    let ids = [1u64, 5, 8, 11, 17, 32];
    println!(
        "{}",
        ids.iter()
            .filter(|i| fresh.iter().any(|r| r.contains(i)))
            .count()
    );
    for r in &fresh {
        print!("{}..={} ", r.start(), r.end());
    }
    println!();
    let text = "let x = 42;";
    let sp = Span {
        bytes: 4..5,
        line: 1,
    };
    println!("{} {} {}", &text[sp.bytes.clone()], sp.bytes.len(), sp.line);
    println!("{} {}", width(&(3..9)), total(1..4));
    let r = 0..5;
    for i in r.clone() {
        print!("{i} ");
    }
    println!("{:?} {}", r, r.contains(&5));
}
