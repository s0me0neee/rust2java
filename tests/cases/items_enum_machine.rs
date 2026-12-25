use std::collections::HashMap;
#[derive(Debug, Clone, PartialEq, Default)]
enum Conn { #[default] Closed, Opening { tries: u32 }, Open(Session), Failed(String) }
#[derive(Debug, Clone, PartialEq)]
struct Session { id: u32, sent: Vec<u8> }
impl Conn {
    fn advance(&mut self) -> &'static str {
        match self {
            Conn::Closed => { *self = Conn::Opening { tries: 1 }; "opening" }
            Conn::Opening { tries } if *tries >= 3 => { *self = Conn::Open(Session { id: *tries, sent: vec![] }); "open" }
            Conn::Opening { tries } => { *tries += 1; "retry" }
            Conn::Open(s) => { s.sent.push(1); s.id += 1; if s.sent.len() > 1 { *self = Conn::Failed(format!("full {}", s.id)); } "sent" }
            Conn::Failed(m) => { m.push('!'); if m.len() > 8 { self.reset(); } "failed" }
        }
    }
    fn reset(&mut self) { *self = Conn::default(); }
    fn take(&mut self) -> Conn { std::mem::take(self) }
    fn is_open(&self) -> bool { matches!(self, Conn::Open(_)) }
    fn run(&mut self, n: usize) -> Vec<&'static str> { let mut out = vec![]; for _ in 0..n { out.push(self.advance()); } out }
}
struct Pool { conns: HashMap<u8, Conn>, list: Vec<Conn>, cur: Option<Conn>, pair: (Conn, u8), boxed: Box<Conn> }
impl Pool {
    fn step(&mut self, k: u8) -> bool { if let Some(c) = self.conns.get_mut(&k) { c.advance(); c.is_open() } else { false } }
    fn all(&mut self) { for c in self.conns.values_mut() { c.advance(); } for c in &mut self.list { if let Conn::Opening { tries } = c { *tries *= 2; } } for (i, c) in self.list.iter_mut().enumerate() { if i == 0 { *c = Conn::Failed("f".into()); } else { c.advance(); } } }
    fn current(&mut self) -> &mut Conn { self.cur.get_or_insert(Conn::Closed) }
}
fn drive(c: &mut Conn, times: u32) { for _ in 0..times { c.advance(); } if !c.is_open() { *c = Conn::Failed(String::from("x")); } }
fn main() {
    let mut c = Conn::Closed; println!("{:?}", c.run(9)); println!("{c:?}"); println!("{:?} {c:?}", c.clone()); let old = c.take(); println!("{old:?} {c:?}");
    let mut p = Pool { conns: HashMap::from([(1, Conn::Closed)]), list: vec![Conn::Closed, Conn::Opening { tries: 2 }], cur: None, pair: (Conn::Closed, 7), boxed: Box::new(Conn::Closed) };
    for _ in 0..4 { print!("{} ", p.step(1)); } println!("{:?}", p.conns[&1]); println!("{}", p.step(9)); p.all(); println!("{:?} {:?}", p.list, p.conns[&1]);
    p.current().advance(); p.current().advance(); println!("{:?}", p.cur); if let Some(c) = &mut p.cur { c.advance(); } if let Some(Conn::Opening { tries }) = &mut p.cur { *tries += 10; } println!("{:?}", p.cur);
    p.pair.0.advance(); p.boxed.advance(); *p.boxed = Conn::Failed("b".into()); println!("{:?} {:?}", p.pair, p.boxed); drive(&mut p.pair.0, 1); drive(&mut p.list[1], 1); drive(&mut p.boxed, 0); println!("{:?} {:?} {:?}", p.pair, p.list[1], p.boxed);
    p.conns.entry(5).or_default().advance(); p.conns.entry(5).or_insert(Conn::Closed).advance(); println!("{:?}", p.conns[&5]); let e = p.conns.get_mut(&5).unwrap(); e.advance(); e.advance(); println!("{:?}", p.conns[&5]);
    let mut a = Conn::Closed; let mut b = Conn::Failed("q".into()); std::mem::swap(&mut a, &mut b); println!("{a:?} {b:?}"); { let r = &mut a; r.reset(); r.advance(); } println!("{a:?}"); let r = if b.is_open() { &mut a } else { &mut b }; r.advance(); println!("{a:?} {b:?}");
    let old = std::mem::replace(&mut p.list[0], Conn::Closed); println!("{old:?} {:?}", p.list[0]); p.list.iter_mut().for_each(|c| c.reset()); println!("{:?}", p.list);
}
