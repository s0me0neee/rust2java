use std::collections::HashMap;
struct Grid { w: usize, cells: Vec<i32>, name: String }
impl Grid {
    fn at(&mut self, x: usize, y: usize) -> &mut i32 { &mut self.cells[y * self.w + x] }
    fn name_mut(&mut self) -> &mut String { &mut self.name }
    fn try_at(&mut self, i: usize) -> Option<&mut i32> { self.cells.get_mut(i) }
}
fn biggest(v: &mut Vec<i32>) -> &mut i32 { let mut i = 0; for j in 1..v.len() { if v[j] > v[i] { i = j; } } &mut v[i] }
fn count<'a>(m: &'a mut HashMap<String, u32>, k: &str) -> &'a mut u32 { m.entry(k.to_string()).or_insert(0) }
fn bump(n: &mut i32) { *n += 100; }
fn main() {
    let mut g = Grid { w: 2, cells: vec![1, 2, 3, 4], name: "g".into() };
    *g.at(1, 1) += 10; *g.at(0, 0) = 7; let corner = *g.at(1, 0); println!("{:?} {}", g.cells, corner);
    g.name_mut().push_str("rid"); println!("{}", g.name);
    if let Some(c) = g.try_at(2) { *c *= 5; } let none = g.try_at(9).is_none(); println!("{:?} {}", g.cells, none);
    let mut v = vec![3, 9, 4]; *biggest(&mut v) = 0; let b = biggest(&mut v); *b += 1; bump(b); println!("{v:?}");
    let mut m = HashMap::new(); *count(&mut m, "a") += 1; *count(&mut m, "a") += 1; println!("{}", m["a"]);
}
