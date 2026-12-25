use std::collections::hash_map::Entry;
use std::collections::{BTreeMap, HashMap, btree_map};
fn bump(m: &mut HashMap<String, i32>, k: &str) -> &'static str {
    match m.entry(k.to_string()) {
        Entry::Occupied(mut e) => {
            *e.get_mut() += 1;
            "seen"
        }
        Entry::Vacant(e) => {
            e.insert(1);
            "new"
        }
    }
}
fn main() {
    let mut m = HashMap::new();
    println!(
        "{} {} {}",
        bump(&mut m, "a"),
        bump(&mut m, "a"),
        bump(&mut m, "b")
    );
    println!("{} {}", m["a"], m["b"]);
    let mut lists: BTreeMap<u32, Vec<i32>> = BTreeMap::new();
    for (k, v) in [(1, 10), (2, 20), (1, 11), (3, 30)] {
        match lists.entry(k) {
            btree_map::Entry::Occupied(mut o) => o.get_mut().push(v),
            btree_map::Entry::Vacant(slot) => {
                slot.insert(vec![v]);
            }
        }
    }
    println!("{lists:?}");
    if let btree_map::Entry::Occupied(e) = lists.entry(1) {
        println!("removing {} with {}", e.key(), e.get().len());
        let old = e.remove();
        println!("{old:?}");
    }
    if let btree_map::Entry::Vacant(e) = lists.entry(9) {
        e.insert(vec![9]);
    }
    println!("{lists:?}");
    let mut c: BTreeMap<char, i64> = BTreeMap::new();
    for ch in "hello".chars() {
        let n = match c.entry(ch) {
            btree_map::Entry::Vacant(v) => *v.insert(1),
            btree_map::Entry::Occupied(mut o) => {
                let old = o.insert(100);
                old + *o.get()
            }
        };
        println!("{ch} {n}");
    }
    match c.entry('h') {
        btree_map::Entry::Occupied(o) => {
            let v = o.into_mut();
            *v += 5;
        }
        btree_map::Entry::Vacant(_) => unreachable!(),
    }
    println!("{c:?}");
}
