struct S { a: i32, b: i32, t: String }
fn main() {
    let (mut x, mut y) = (1, 2);
    let r = if x < y { &mut x } else { &mut y }; *r += 10; println!("{x} {y}");
    let mut s = S { a: 1, b: 2, t: "t".into() };
    let p = &mut s.a; *p += 5; *p *= 2; println!("{} {}", s.a, s.b);
    let which = true; let q = if which { &mut s.a } else { &mut s.b }; *q = 0; println!("{} {} {}", s.a, s.b, s.t);
    let mut v = vec![1, 2, 3]; let last = v.last_mut().unwrap(); *last = 30; println!("{v:?}");
    let e = &mut v[0]; *e += 1; println!("{v:?}");
    for slot in [&mut s.a, &mut s.b] { *slot += 1; } println!("{} {}", s.a, s.b);
    let t = &mut s.t; t.push('!'); *t = t.to_uppercase(); println!("{}", s.t);
    let mut arr = [[0; 2]; 2]; let c = &mut arr[1][0]; *c = 4; println!("{arr:?}");
    let mut o = Some(3); if let Some(n) = &mut o { *n += 1; } if let Some(n) = o.as_mut() { *n *= 2; } println!("{o:?}");
}
