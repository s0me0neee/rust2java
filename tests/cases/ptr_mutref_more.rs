use std::collections::HashMap;
struct Bank { accounts: HashMap<String, i64>, log: Vec<String>, last: Option<i64>, tot: (i64, i64) }
impl Bank {
    fn account(&mut self, k: &str) -> Option<&mut i64> { self.accounts.get_mut(k) }
    fn need(&mut self, k: &str) -> Result<&mut i64, String> { self.accounts.get_mut(k).ok_or_else(|| format!("no {k}")) }
    fn last_mut(&mut self) -> Option<&mut i64> { self.last.as_mut() }
    fn side(&mut self, left: bool) -> &mut i64 { if left { &mut self.tot.0 } else { &mut self.tot.1 } }
    fn log_line(&mut self) -> &mut String { self.log.push(String::new()); self.log.last_mut().unwrap() }
    fn both(&mut self) -> (&mut i64, &mut Vec<String>) { (&mut self.tot.0, &mut self.log) }
    fn pay(&mut self, k: &str, n: i64) -> Result<i64, String> { let a = self.need(k)?; *a -= n; let left = *a; *self.side(false) += n; Ok(left) }
}
struct Wrap<'a>(&'a mut i32);
impl<'a> Wrap<'a> { fn add(&mut self, n: i32) -> &mut Self { *self.0 += n; self } }
enum Target<'a> { Num(&'a mut i32), Text(&'a mut String), Nothing }
fn apply(t: Target) { match t { Target::Num(n) => *n += 1, Target::Text(s) => s.push('?'), Target::Nothing => {} } }
fn opt(out: Option<&mut String>, s: &str) { if let Some(o) = out { o.push_str(s); } }
fn reset(refs: &mut [&mut i32]) { for r in refs.iter_mut() { **r = 0; } }
fn main() {
    let mut b = Bank { accounts: HashMap::from([("a".to_string(), 10), ("b".to_string(), 5)]), log: vec![], last: Some(1), tot: (0, 0) };
    if let Some(x) = b.account("a") { *x += 1; } *b.account("b").unwrap() *= 3; println!("{} {}", b.accounts["a"], b.accounts["b"]);
    println!("{:?} {:?}", b.pay("a", 4), b.pay("z", 1)); println!("{:?}", b.tot);
    b.last_mut().map(|x| *x = 9); println!("{:?}", b.last); if let Some(x) = b.last_mut() { *x += 1; } println!("{:?}", b.last);
    b.log_line().push_str("one"); { let l = b.log_line(); l.push_str("two"); l.push('!'); } println!("{:?}", b.log);
    { let (t, l) = b.both(); *t += 7; l.push("three".into()); } println!("{:?} {:?}", b.tot, b.log);
    let mut n = 1; Wrap(&mut n).add(2).add(3); println!("{n}");
    let mut s = String::from("hm"); apply(Target::Num(&mut n)); apply(Target::Text(&mut s)); apply(Target::Nothing); println!("{n} {s}");
    opt(Some(&mut s), "ok"); opt(None, "no"); println!("{s}");
    let (mut p, mut q) = (3, 4); reset(&mut [&mut p, &mut q]); println!("{p} {q}");
    let mut w = 5; { let mut refs: Vec<&mut i32> = Vec::new(); refs.push(&mut w); refs.push(&mut n); for r in &mut refs { **r *= 2; } *refs[0] += 1; println!("{}", refs.len()); } println!("{w} {n}");
}
