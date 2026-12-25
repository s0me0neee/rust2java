#[derive(Debug, Clone, Copy, PartialEq)] enum Dir { N, E, S, W }
impl Dir { fn right(&mut self) { *self = match *self { Dir::N => Dir::E, Dir::E => Dir::S, Dir::S => Dir::W, Dir::W => Dir::N }; } fn left(&mut self) { for _ in 0..3 { self.right(); } } fn turned(mut self) -> Dir { self.right(); self } }
#[derive(Debug, Clone)] enum Cmd { Turn(Dir), Go { dir: Dir, n: i32 }, Many(Vec<Cmd>), Opt(Option<i32>), Pair((i32, String), bool) }
impl Cmd {
    fn tweak(&mut self) { match self { Cmd::Turn(d) => d.right(), Cmd::Go { dir, n } => { dir.left(); *n -= 1; if *n < 0 { *self = Cmd::Many(vec![]); } } Cmd::Many(v) => { for c in v.iter_mut() { c.tweak(); } v.push(Cmd::Turn(Dir::N)); } Cmd::Opt(Some(n)) => *n *= 2, Cmd::Opt(o) => *o = Some(1), Cmd::Pair((n, s), flag) => { *n += 1; s.push_str("+"); *flag = !*flag; } } }
}
struct Robot { dir: Dir, log: Vec<Cmd>, pos: (i32, i32) }
impl Robot { fn exec(&mut self, c: &Cmd) { match c { Cmd::Turn(d) => self.dir = *d, Cmd::Go { dir, n } => { self.dir = *dir; match self.dir { Dir::N => self.pos.1 += n, Dir::S => self.pos.1 -= n, Dir::E => self.pos.0 += n, Dir::W => self.pos.0 -= n } } Cmd::Many(v) => for c in v { self.exec(c); }, _ => {} } self.dir.right(); self.log.push(c.clone()); } }
fn main() {
    let mut d = Dir::N; d.left(); println!("{d:?} {:?} {d:?}", d.turned()); let dirs = [Dir::N, Dir::E]; let mut ds = dirs; ds[0].right(); ds[1] = Dir::W; println!("{dirs:?} {ds:?}");
    let mut cmds = vec![Cmd::Turn(Dir::W), Cmd::Go { dir: Dir::N, n: 1 }, Cmd::Go { dir: Dir::E, n: 0 }, Cmd::Many(vec![Cmd::Opt(Some(4)), Cmd::Opt(None)]), Cmd::Pair((1, "p".into()), true)];
    let copy = cmds.clone(); for c in &mut cmds { c.tweak(); } println!("{cmds:?}"); println!("{copy:?}");
    if let Some(Cmd::Many(v)) = cmds.get_mut(3) { v[0].tweak(); v.truncate(1); } println!("{:?}", cmds[3]); if let Cmd::Pair((_, s), _) = &mut cmds[4] { s.insert(0, '<'); } println!("{:?}", cmds[4]);
    let mut r = Robot { dir: Dir::S, log: vec![], pos: (0, 0) }; for c in &cmds { r.exec(c); } println!("{:?} {:?} {}", r.dir, r.pos, r.log.len());
    let Cmd::Turn(first) = &mut cmds[0] else { panic!("no") }; first.right(); first.right(); println!("{:?}", cmds[0]);
    let mut k = Cmd::Opt(Some(3)); while let Cmd::Opt(Some(n)) = &mut k { *n -= 1; if *n == 0 { k = Cmd::Opt(None); } } println!("{k:?}");
}
