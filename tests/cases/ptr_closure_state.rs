fn main() {
    let mut total = 0;
    let mut names: Vec<String> = vec![];
    let mut add = |n: i32, s: &str| {
        total += n;
        names.push(s.to_string());
        if let Some(l) = names.last_mut() {
            l.push('?');
        }
    };
    add(1, "a");
    add(2, "b");
    println!("{total} {names:?}");
    let mut f: Box<dyn FnMut(&mut i32)> = Box::new(|n| *n += 1);
    let mut x = 1;
    f(&mut x);
    println!("{x}");
}
