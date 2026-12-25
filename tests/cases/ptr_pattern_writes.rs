#[derive(Debug)]
struct S { o: Option<i32>, name: Option<String>, pair: (i32, i32), list: Vec<Option<i32>> }
impl S {
    fn inc(&mut self) { if let Some(n) = &mut self.o { *n += 1; } }
    fn dbl(&mut self) { match &mut self.o { Some(n) => *n *= 2, None => self.o = Some(1) } }
    fn add(&mut self) { if let Some(n) = self.o.as_mut() { *n += 10; } }
    fn shout(&mut self) { if let Some(s) = &mut self.name { s.push('!'); } }
    fn all(&mut self) { for o in self.list.iter_mut() { if let Some(n) = o { *n += 1; } else { *o = Some(0); } } }
}
fn touch(o: &mut Option<i32>) { if let Some(n) = o { *n -= 1; } match o { Some(n) if *n > 100 => *n = 0, Some(_) => {}, None => *o = Some(7) } }
fn main() {
    let mut s = S { o: Some(3), name: Some("a".into()), pair: (1, 2), list: vec![Some(1), None] };
    s.inc(); s.dbl(); s.add(); s.shout(); s.all(); println!("{s:?}");
    let mut o = Some(3); if let Some(n) = &mut o { *n += 1; } println!("{o:?}"); touch(&mut o); println!("{o:?}");
    let mut e: Option<i32> = None; touch(&mut e); println!("{e:?}"); touch(&mut s.o); println!("{:?}", s.o);
    let (a, b) = &mut s.pair; *a += 5; std::mem::swap(a, b); println!("{:?}", s.pair);
    let mut words = Some(String::from("hi")); if let Some(w) = words.as_mut() { w.push_str(" there"); } while let Some(w) = &mut words { if w.len() > 10 { break; } w.push('.'); } println!("{words:?}");
    let mut t = (1, String::from("x")); let (n, x) = &mut t; *n += 1; x.push('y'); println!("{t:?}");
    if let Some(n) = o.as_mut().filter(|n| **n > 1) { *n = 100; } println!("{o:?}");
}
