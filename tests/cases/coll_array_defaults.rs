#[derive(Debug, Default, Clone)]
struct S {
    a: [i32; 4],
    b: [[bool; 2]; 2],
    n: Option<[u8; 2]>,
}
fn main() {
    let s = S::default();
    println!("{:?}", s);
    let g: [i32; 3] = Default::default();
    println!("{:?}", g);
    let z = <[i32; 2]>::default();
    println!("{:?} {:?}", z, std::mem::take(&mut S::default().a));
}
