// Writing a field of a tuple held in a Vec or map slot rebuilds the tuple in place.
use std::collections::{BTreeMap, HashMap};

fn main() {
    let mut vs = vec![(1, 2), (3, 4)];
    for p in vs.iter_mut() {
        p.1 *= 10;
    }
    for (a, b) in vs.iter_mut() {
        *a += 100;
        *b = *a * 2;
    }
    let mut named: Vec<(String, u64, Vec<i32>)> =
        vec![("x".into(), 1, vec![]), ("y".into(), 2, vec![9])];
    for (name, score, hist) in named.iter_mut() {
        *score *= 10;
        hist.push(*score as i32);
        name.push('?');
    }
    for (_, s, _) in &mut named {
        *s += 1;
    }

    let mut m: BTreeMap<&str, (i64, i64)> = BTreeMap::new();
    m.insert("p", (1, 1));
    m.insert("q", (2, 3));
    for (k, (lo, hi)) in m.iter_mut() {
        *lo -= 1;
        *hi += k.len() as i64;
    }
    for v in m.values_mut() {
        v.0 *= 7;
    }
    if let Some(v) = m.get_mut("q") {
        v.1 += 1000;
    }
    let w = m.get_mut("p").unwrap();
    w.1 -= 50;

    let mut days: BTreeMap<String, (u32, u32)> = BTreeMap::new();
    for line in ["a,Day", "b,Night", "a,Night", "a,Day"] {
        let (who, when) = line.split_once(',').unwrap();
        let e = days.entry(who.to_string()).or_insert((0, 0));
        if when == "Day" {
            e.0 += 1;
        } else {
            e.1 += 1;
        }
    }
    let mut h: HashMap<u8, (bool, char)> = HashMap::new();
    h.insert(1, (false, 'a'));
    for (_, (flag, c)) in h.iter_mut() {
        *flag = !*flag;
        *c = 'z';
    }
    println!("{:?}\n{:?}\n{:?}\n{:?}\n{:?}", vs, named, m, days, h);
}
