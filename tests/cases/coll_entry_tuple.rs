use std::collections::HashMap;
fn main() {
    let mut m: HashMap<i32, (i32, i32)> = HashMap::new();
    m.entry(1).or_insert((0, 0)).0 += 1;
    let e = m.entry(1).or_insert((0, 0));
    e.1 += 5;
    e.0 *= 3;
    println!("{:?}", m[&1]);
    let mut o: HashMap<i32, Option<i32>> = HashMap::new();
    *o.entry(1).or_default() = Some(4);
    if let Some(Some(x)) = o.get_mut(&1) {
        *x += 1;
    }
    println!("{:?}", o[&1]);
}
