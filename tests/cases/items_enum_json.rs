use std::collections::HashMap;
#[derive(Debug, Clone, PartialEq)] enum Tok { Num(f64), Op(char), End }
struct Lexer<'a> { src: &'a [u8], pos: usize, cur: Tok }
impl<'a> Lexer<'a> { fn next(&mut self) -> Tok { while self.pos < self.src.len() && self.src[self.pos] == b' ' { self.pos += 1; } let t = if self.pos >= self.src.len() { Tok::End } else { let c = self.src[self.pos]; self.pos += 1; if c.is_ascii_digit() { Tok::Num((c - b'0') as f64) } else { Tok::Op(c as char) } }; std::mem::replace(&mut self.cur, t) } }
#[derive(Debug, Clone)] enum Json { Null, Num(i64), Arr(Vec<Json>), Obj(HashMap<String, Json>) }
impl Json {
    fn get_mut(&mut self, k: &str) -> Option<&mut Json> { match self { Json::Obj(m) => m.get_mut(k), _ => None } }
    fn at_mut(&mut self, i: usize) -> Option<&mut Json> { if let Json::Arr(v) = self { v.get_mut(i) } else { None } }
    fn inc(&mut self) { match self { Json::Num(n) => *n += 1, Json::Arr(v) => v.iter_mut().for_each(|x| x.inc()), Json::Obj(m) => for v in m.values_mut() { v.inc(); }, Json::Null => *self = Json::Num(0) } }
    fn entry(&mut self, k: &str) -> &mut Json { if !matches!(self, Json::Obj(_)) { *self = Json::Obj(HashMap::new()); } match self { Json::Obj(m) => m.entry(k.to_string()).or_insert(Json::Null), _ => unreachable!() } }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)] enum Cell { Dead, Alive } impl Cell { fn toggle(&mut self) { *self = match *self { Cell::Dead => Cell::Alive, Cell::Alive => Cell::Dead }; } }
struct Grid { w: usize, cells: Vec<Cell>, rows: Vec<Vec<Cell>> } impl Grid { fn flip(&mut self, i: usize) { let ix = i % self.cells.len(); self.cells[ix].toggle(); self.rows[i / self.w][i % self.w].toggle(); } fn count(&self) -> usize { self.cells.iter().filter(|c| **c == Cell::Alive).count() + self.rows.iter().flatten().filter(|&&c| c == Cell::Alive).count() } }
fn main() {
    let mut l = Lexer { src: b"1 + 2", pos: 0, cur: Tok::End }; l.next(); while l.cur != Tok::End { println!("{:?}", l.next()); }
    let mut j = Json::Arr(vec![Json::Num(1), Json::Null, Json::Obj(HashMap::from([("a".to_string(), Json::Num(5))]))]); j.inc(); println!("{j:?}"); if let Some(x) = j.at_mut(2).and_then(|o| o.get_mut("a")) { x.inc(); *x = Json::Arr(vec![x.clone()]); } println!("{j:?}"); j.at_mut(0).unwrap().inc(); if let Some(Json::Num(n)) = j.at_mut(0) { *n *= 10; } println!("{j:?}");
    let mut r = Json::Null; *r.entry("k") = Json::Num(3); r.entry("k").inc(); println!("{r:?}"); let e = r.entry("k"); e.inc(); println!("{r:?}");
    let mut g = Grid { w: 2, cells: vec![Cell::Dead; 4], rows: vec![vec![Cell::Dead; 2]; 2] }; g.flip(1); g.flip(3); g.flip(1); g.flip(2); println!("{} {:?}", g.count(), g.rows); for row in g.rows.iter_mut() { for c in row.iter_mut() { c.toggle(); } } for (i, c) in g.cells.iter_mut().enumerate() { if i % 2 == 0 { *c = Cell::Alive; } } println!("{} {:?}", g.count(), g.rows);
}
