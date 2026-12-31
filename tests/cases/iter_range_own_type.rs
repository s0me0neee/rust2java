#[derive(Debug, Clone, PartialEq)]
struct Range {
    lo: i32,
    hi: i32,
}
impl Range {
    fn as_std(&self) -> std::ops::Range<i32> {
        self.lo..self.hi
    }
}
fn len(r: &std::ops::Range<i32>) -> i32 {
    r.end - r.start
}
fn main() {
    let r = Range { lo: 2, hi: 6 };
    let s = r.as_std();
    println!("{:?} {:?} {} {}", r, s, len(&s), s.clone().sum::<i32>());
    let g = |x: std::ops::RangeInclusive<char>| x.count();
    println!("{}", g('a'..='f'));
}
