fn add(v: &mut Vec<(String, Vec<i32>)>, n: i32) -> Result<usize, String> {
    let (name, items) = v.last_mut().ok_or("no section")?;
    items.push(n);
    Ok(items.len() + name.len())
}
fn find(v: &mut [(String, Vec<i32>)], k: &str) -> Option<i32> {
    let (_, items) = v.iter_mut().find(|(n, _)| n == k)?;
    items.push(0);
    items.first().copied()
}
fn main() {
    let mut v = vec![];
    println!("{:?}", add(&mut v, 1));
    v.push(("one".to_string(), vec![]));
    println!("{:?} {:?}", add(&mut v, 1), add(&mut v, 2));
    let (_, items) = v.last_mut().unwrap();
    items.push(3);
    let (n, items) = &mut v[0];
    items.push(4);
    println!("{n}"); println!("{:?}", find(&mut v, "one")); println!("{:?}", find(&mut v, "two"));
    println!("{v:?}");
}
