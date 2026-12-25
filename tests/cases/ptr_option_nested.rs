fn main() {
    let mut o = Some(Some(1));
    if let Some(Some(x)) = &mut o {
        *x += 1;
    }
    if let Some(i) = &mut o {
        *i = i.map(|x| x * 2);
    }
    println!("{o:?}");
    if let Some(i) = o.as_mut() {
        *i = None;
    }
    println!("{o:?}");
}
