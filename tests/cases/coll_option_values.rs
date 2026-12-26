use std::collections::{BTreeMap, HashSet, VecDeque};
#[derive(Debug, Clone, Copy, PartialEq)]
struct Date { y: i32, d: u32 }
impl Date {
    fn new(y: i32, d: u32) -> Option<Date> {
        if d > 366 { return None; }
        let mut out = Date { y, d };
        out.y += 0;
        Some(out)
    }
    fn next(mut self) -> Option<Date> { self.d += 1; Date::new(self.y, self.d) }
}
static ROMAN: [(u32, &str); 3] = [(10, "X"), (5, "V"), (1, "I")];
static NAMES: &[&str] = &["a", "b"];
fn roman(mut n: u32) -> String {
    let mut s = String::new();
    for &(v, t) in ROMAN.iter() { while n >= v { s.push_str(t); n -= v; } }
    s
}
fn main() {
    let mut v = vec![1, 2];
    v.extend(Some(3));
    v.extend(None::<i32>);
    let last = v.iter().find(|x| **x > 2).copied();
    v.extend(last);
    println!("{v:?}");
    let mut s: HashSet<i32> = HashSet::new();
    s.extend(v.iter().max().copied());
    let mut q: VecDeque<i32> = VecDeque::new();
    q.extend(v.first().copied());
    let mut m: BTreeMap<i32, char> = BTreeMap::new();
    m.extend(Some((1, 'a')));
    println!("{s:?} {q:?} {m:?}");
    let mut grid = [[None; 3]; 2];
    grid[1][2] = Some('x');
    println!("{grid:?}");
    let mut st = vec![1, 2, 3];
    st.pop(); st.pop();
    st.pop();
    st.pop();
    println!("{} {} {}", st.len(), roman(27), NAMES.len());
    let d = Date::new(2024, 366).unwrap();
    println!("{:?} {:?} {d:?}", d.next(), Date::new(2023, 364).and_then(Date::next));
}
