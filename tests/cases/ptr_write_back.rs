struct P { pos: usize, src: Vec<u8>, seen: Option<u32>, name: String }
fn digit(src: &[u8], pos: &mut usize) -> Option<u32> { let b = *src.get(*pos)?; if b.is_ascii_digit() { *pos += 1; Some((b - b'0') as u32) } else { None } }
fn skip(src: &[u8], pos: &mut usize) -> bool { let was = *pos; while *pos < src.len() && src[*pos] == b' ' { *pos += 1; } *pos > was }
fn bump(n: &mut usize) -> usize { *n += 1; *n }
fn fill(o: &mut Option<u32>, v: u32) -> bool { if o.is_none() { *o = Some(v); true } else { false } }
fn grow(s: &mut String) -> usize { s.push('x'); s.len() }
impl P {
    fn number(&mut self) -> Option<u32> { let mut n = digit(&self.src, &mut self.pos)?; while let Some(d) = digit(&self.src, &mut self.pos) { n = n * 10 + d; } Some(n) }
    fn sum(&mut self) -> u32 { let mut t = 0; loop { if skip(&self.src, &mut self.pos) { continue; } match self.number() { Some(n) => t += n, None => break } } t }
}
fn main() {
    let mut p = P { pos: 0, src: b"12 7  30".to_vec(), seen: None, name: "n".into() };
    println!("{} {}", p.sum(), p.pos);
    let t = p.pos + bump(&mut p.pos); println!("{t} {}", p.pos);
    let u = bump(&mut p.pos) + bump(&mut p.pos) * 10; println!("{u} {}", p.pos);
    if fill(&mut p.seen, 4) && !fill(&mut p.seen, 5) { println!("{:?}", p.seen); }
    if p.pos > 100 && bump(&mut p.pos) > 0 { println!("no"); } println!("{}", p.pos);
    println!("{} {}", grow(&mut p.name), p.pos); println!("{}", p.name);
    let mut v = vec![1usize, 2]; println!("{}", bump(&mut v[1])); println!("{v:?}");
    let (mut a, mut b) = (1usize, 2usize); bump(&mut a); let c = bump(&mut b); println!("{a} {b} {c}");
    let (mut lo, hi) = (0usize, 3usize); let mut step = || { lo += 1; lo }; step(); step(); println!("{lo} {hi}");
}
