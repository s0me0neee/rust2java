struct P { pos: i32, v: Vec<i32> }
impl P {
    fn next(&mut self) -> Option<i32> { self.pos += 1; self.v.get(self.pos as usize - 1).copied() }
    fn a(&mut self) -> Option<i32> { Some(self.pos * 100 + self.next()?) }
    fn b(&mut self) -> Option<(i32, i32)> { Some((self.pos, self.next()?)) }
    fn c(&mut self) -> Option<Vec<i32>> { Some(vec![self.pos, self.next()?, self.pos]) }
    fn d(&mut self) -> Option<i32> { Some(sub(self.pos, self.next()?)) }
    fn e(&mut self) -> Option<bool> { Some(self.pos < self.next()?) }
}
fn sub(a: i32, b: i32) -> i32 { a - b }
fn show(p: &mut P) -> Option<()> { let (a, b, c) = (p.pos, p.next()?, p.pos); println!("{a} {b} {c}"); Some(()) }
fn main() {
    let mut p = P { pos: 0, v: vec![5, 6, 7, 8, 9, 10, 11] };
    println!("{:?}", p.a()); println!("{:?}", p.b()); println!("{:?}", p.c()); println!("{:?}", p.d()); println!("{:?}", p.e()); show(&mut p); println!("{:?}", p.a()); println!("{:?}", p.a()); 
}
