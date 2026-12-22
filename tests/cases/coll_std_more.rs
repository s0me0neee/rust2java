// append / drain / splice / resize_with / split_off and indexed VecDeque edits.
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};

#[derive(Debug, Default, Clone)]
struct P {
    n: i32,
}

fn main() {
    let mut a = vec![1, 2];
    let mut b = vec![3, 4];
    a.append(&mut b);
    println!("{:?} {:?}", a, b);
    let mut v = vec![1, 2, 3, 4, 5];
    let tail: Vec<i32> = v.drain(3..).collect();
    let head: Vec<i32> = v.drain(..1).collect();
    println!("{:?} {:?} {:?}", tail, head, v);
    let mut w = vec![1, 2, 3, 4, 5];
    let cut: Vec<i32> = w.splice(1..3, [7, 8, 9]).collect();
    let src = vec![0, 0];
    w.splice(4.., src.iter().map(|x| x + 1));
    println!("{:?} {:?}", w, cut);

    let mut d: VecDeque<i32> = (1..=5).collect();
    d.insert(1, 9);
    let r = d.remove(0);
    let none = d.remove(99);
    d.swap(0, 2);
    d.truncate(4);
    let mut e: VecDeque<i32> = VecDeque::from([7, 8]);
    d.append(&mut e);
    for x in d.iter_mut() {
        *x *= 10;
    }
    println!("{:?} {:?} {:?} {}", d, r, none, e.len());

    let mut m: HashMap<&str, i32> = HashMap::new();
    m.insert("a", 1);
    m.insert("b", 2);
    m.retain(|_, v| *v > 0);
    let mut drained: Vec<(&str, i32)> = m.drain().collect();
    drained.sort();
    println!("{:?} {}", drained, m.is_empty());
    let mut hs: HashSet<i32> = (1..6).collect();
    hs.retain(|x| x % 2 == 1);
    let mut odd: Vec<i32> = hs.drain().collect();
    odd.sort();
    println!("{:?} {}", odd, hs.len());
    let mut s: BTreeSet<i32> = (1..4).collect();
    let mut s2: BTreeSet<i32> = (3..6).collect();
    s.append(&mut s2);
    let mut bm: BTreeMap<i32, i32> = BTreeMap::from([(1, 1)]);
    let mut bm2: BTreeMap<i32, i32> = BTreeMap::from([(1, 5), (2, 2)]);
    bm.append(&mut bm2);
    let vals: Vec<i32> = bm.clone().into_values().collect();
    println!("{:?} {} {:?} {} {:?}", s, s2.len(), bm, bm2.len(), vals);

    let mut t = String::from("hello world");
    let word: String = t.drain(..6).collect();
    let rest = t.split_off(3);
    let mut u = String::from("abcdef");
    let mid: Vec<char> = u.drain(1..=2).collect();
    println!("[{word}] [{t}] [{rest}] {:?} {u}", mid);

    let mut ints: Vec<i32> = vec![];
    ints.resize_with(3, || 7);
    let mut rows: Vec<Vec<i32>> = vec![];
    rows.resize_with(2, Vec::new);
    rows[0].push(1);
    let mut ps: Vec<P> = vec![];
    ps.resize_with(2, Default::default);
    ps[0].n = 5;
    let o: Option<i32> = None;
    println!("{:?} {:?} {:?} {}", ints, rows, ps, o.unwrap_or_else(Default::default));
}
