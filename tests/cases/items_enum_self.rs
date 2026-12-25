#[derive(Debug, Clone, Copy, PartialEq)]
enum Light { Red, Green }
impl Light { fn flip(&mut self) { *self = match self { Light::Red => Light::Green, Light::Green => Light::Red }; } }
#[derive(Debug, Clone, PartialEq)]
enum St { Idle, Run { n: u32 }, Done(String) }
impl St { fn step(&mut self) -> bool { match self { St::Idle => { *self = St::Run { n: 0 }; true } St::Run { n } if *n < 2 => { *n += 1; true } St::Run { .. } => { *self = St::Done("ok".into()); true } St::Done(_) => false } } }
struct M { l: Light, st: St, all: Vec<St> }
fn set(s: &mut St) { *s = St::Done("set".into()); }
fn main() {
    let mut l = Light::Red; l.flip(); println!("{l:?}");
    let mut m = M { l, st: St::Idle, all: vec![St::Idle, St::Run { n: 1 }] }; m.l.flip(); println!("{:?}", m.l);
    while m.st.step() { println!("{:?}", m.st); }
    for s in m.all.iter_mut() { s.step(); } println!("{:?}", m.all); for s in &mut m.all { *s = St::Idle; } println!("{:?}", m.all);
    set(&mut m.st); println!("{:?}", m.st); set(&mut m.all[1]); println!("{:?}", m.all); let mut x = St::Idle; set(&mut x); println!("{x:?}");
}
