fn main() {
    let mut b = Box::new(5);
    *b += 1;
    let r = &mut *b;
    *r += 1;
    println!("{b}");
    let mut v = vec![Box::new(1)];
    *v[0] += 1;
    for x in v.iter_mut() {
        **x *= 2;
    }
    println!("{v:?}");
    let mut o = Some(Box::new(1));
    if let Some(x) = o.as_deref_mut() {
        *x += 1;
    }
    if let Some(x) = &mut o {
        **x += 1;
    }
    println!("{o:?}");
}
