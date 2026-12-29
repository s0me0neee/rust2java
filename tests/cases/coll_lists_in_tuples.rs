fn main() {
    for (ls, m) in [(vec!["a", "b"], 10u64), (vec!["c"], 9)] {
        println!("{} {m}", ls.len());
    }
    for (n, v) in vec![(1, vec![1, 2]), (2, vec![])] {
        println!("{n} {v:?}");
    }
    let t = [("x", vec![1.5, 2.0]), ("y", vec![])];
    for (k, v) in &t {
        println!("{k} {}", v.len());
    }
    for (a, b, c) in [(1, vec!['a'], "s"), (2, vec!['b', 'c'], "t")] {
        println!("{a} {b:?} {c}");
    }
    let o: Vec<(Option<i32>, Vec<i32>)> = vec![(Some(1), vec![1]), (None, vec![])];
    println!("{o:?}");
    for v in [vec![1], vec![2, 3]] {
        println!("{v:?}");
    }
    let (p, q) = (vec![1, 2], vec!["z"]);
    println!("{p:?} {q:?}");
    use std::collections::{HashMap, HashSet};
    let m: HashMap<&str, (Vec<i32>, i32)> = HashMap::from([("k", (vec![7], 1))]);
    println!("{:?}", m["k"]);
    let mut w = vec![(vec![1], 5)];
    w.push((vec![], 6));
    w[1].0.push(4);
    println!("{w:?}");
    let s = [(HashSet::from([1]), 2)];
    for (h, n) in &s {
        println!("{} {n}", h.contains(&1));
    }
}
