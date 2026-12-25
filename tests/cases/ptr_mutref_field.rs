struct Ctx<'a> { out: &'a mut String, n: &'a mut usize }
impl Ctx<'_> { fn line(&mut self, s: &str) { self.out.push_str(s); self.out.push('\n'); *self.n += 1; } }
struct Reader<'a> { pos: &'a mut usize, src: &'a [u8] }
impl Reader<'_> { fn next(&mut self) -> Option<u8> { let b = self.src.get(*self.pos).copied(); if b.is_some() { *self.pos += 1; } b } }
fn main() {
    let mut s = String::new(); let mut n = 0;
    { let mut c = Ctx { out: &mut s, n: &mut n }; c.line("a"); c.line("b"); }
    println!("{s}{n}");
    let mut pos = 0; let src = b"hey"; let first = Reader { pos: &mut pos, src }.next(); let second = Reader { pos: &mut pos, src }.next(); println!("{first:?} {second:?} {pos}");
}
