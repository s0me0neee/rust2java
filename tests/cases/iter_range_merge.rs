use std::ops::Range;
fn merge(mut v: Vec<Range<i64>>) -> Vec<Range<i64>> {
    v.sort_by_key(|r| (r.start, r.end));
    let mut out: Vec<Range<i64>> = Vec::new();
    for r in v {
        match out.last_mut() {
            Some(last) if r.start <= last.end => last.end = last.end.max(r.end),
            _ => out.push(r),
        }
    }
    out
}
fn overlap(a: &Range<i64>, b: &Range<i64>) -> Option<Range<i64>> {
    let r = a.start.max(b.start)..a.end.min(b.end);
    if r.is_empty() { None } else { Some(r) }
}
fn main() {
    let m = merge(vec![5..9, 1..3, 2..6, 20..25, 24..30]);
    println!("{:?}", m);
    println!("{}", m.iter().map(|r| r.end - r.start).sum::<i64>());
    println!(
        "{:?} {:?}",
        overlap(&(1..5), &(3..9)),
        overlap(&(1..2), &(3..9))
    );
    let mut it = 0..10;
    let first = it.next();
    let last = it.next_back();
    println!("{:?} {:?} {:?} {:?}", first, last, it, it.len());
    let mut pos = 10..20;
    pos.start += 2;
    while let Some(i) = pos.next() {
        if i % 4 == 0 {
            pos.start += 1;
        }
        print!("{i} ");
    }
    println!("{}", (1..3) == (1..3));
}
