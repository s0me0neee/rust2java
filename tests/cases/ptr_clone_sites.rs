use std::collections::{BTreeMap, BTreeSet, BinaryHeap, HashMap, HashSet, VecDeque};
#[derive(Debug, Clone, PartialEq, Default)]
struct P {
    x: i32,
    tags: Vec<i32>,
}
#[derive(Debug, Clone, Copy, PartialEq)]
struct Q {
    a: [i32; 2],
}
const ZERO: [i32; 3] = [0; 3];
const BASE: Q = Q { a: [1, 1] };
const NAMES: Vec<i32> = Vec::new();
fn dup(p: &P) -> (P, P) {
    (p.clone(), p.clone())
}
fn main() {
    let ps = vec![
        P {
            x: 1,
            tags: vec![1],
        },
        P { x: 2, tags: vec![] },
    ];
    let mut a: Vec<P> = ps.iter().cloned().collect();
    a[0].x = 10;
    a[0].tags.push(5);
    println!("1 {:?} {:?}", ps, a);
    let mut m: BTreeMap<i32, Vec<i32>> = BTreeMap::new();
    m.insert(1, vec![1]);
    let mut v = m.get(&1).cloned().unwrap_or_default();
    v.push(2);
    m.insert(2, v);
    println!("2 {:?}", m);
    let mut w = m.get(&1).unwrap().clone();
    w.push(7);
    println!("3 {:?} {:?}", m, w);
    let mut f = ps.first().cloned().unwrap();
    f.x = 4;
    println!("4 {:?} {:?}", ps[0], f);
    let mut b: Vec<Vec<i32>> = Vec::new();
    b.resize(3, vec![0; 2]);
    b[0][0] = 1;
    println!("5 {:?}", b);
    let mut c = vec![vec![0]; 3];
    c.fill(vec![9]);
    c[1].push(1);
    println!("6 {:?}", c);
    let mut d: Vec<Vec<i32>> = std::iter::repeat(vec![1]).take(3).collect();
    d[2].push(2);
    println!("7 {:?}", d);
    let mut e = vec![(vec![1], 0); 3];
    e[0].0.push(3);
    println!("8 {:?}", e);
    let mut z = ZERO;
    z[0] = 5;
    let mut q = BASE;
    q.a[0] = 7;
    let mut n = NAMES;
    n.push(1);
    println!(
        "9 {:?} {:?} {:?} {:?} {:?} {:?}",
        z, ZERO, q, BASE, n, NAMES
    );
    let t = ([1, 2], 3);
    let mut u = t;
    u.0[0] = 8;
    println!("10 {:?} {:?}", t, u);
    let mut g = ps.clone();
    g.extend_from_slice(&ps);
    g[2].x = 50;
    g.extend(ps.iter().cloned());
    g[4].x = 60;
    println!("11 {:?} {}", ps, g.len());
    let (mut r, s) = dup(&ps[0]);
    r.tags.push(3);
    println!("12 {:?} {:?} {:?}", r, s, ps[0]);
    let hs: HashSet<Vec<i32>> = HashSet::from([vec![1]]);
    for mut k in hs.clone() {
        k.push(2);
        println!("13 {:?} {:?}", k, hs);
    }
    let bs: BTreeSet<Vec<i32>> = BTreeSet::from([vec![2], vec![1, 5]]);
    let mut firsts: Vec<Vec<i32>> = bs.iter().cloned().collect();
    firsts[0].push(1);
    println!(
        "14 {:?} {:?} {:?}",
        bs,
        firsts,
        bs.clone().into_iter().next()
    );
    let mut heap = BinaryHeap::new();
    heap.push((1, vec![1]));
    heap.push((3, vec![2]));
    let mut h2 = heap.clone();
    let (_, mut top) = h2.pop().unwrap();
    top.push(4);
    println!("15 {:?} {:?} {:?}", heap.peek(), top, h2.len());
    let dq: VecDeque<Vec<i32>> = VecDeque::from(vec![vec![1]]);
    let mut dq2 = dq.clone();
    dq2[0].push(1);
    dq2.back_mut().unwrap().push(2);
    println!("16 {:?} {:?}", dq, dq2);
    let last = ps.last().map(|p| p.clone());
    let mut l2 = last.clone();
    l2.as_mut().unwrap().x = 0;
    println!("17 {:?} {:?}", last, l2);
    let mut parts = [vec![1], vec![2]].concat();
    parts.push(3);
    let mut cc = [[P::default(), P::default()], [P::default(), P::default()]].concat();
    cc[0].x = 1;
    println!(
        "18 {:?} {:?}",
        parts,
        cc.iter().map(|p| p.x).collect::<Vec<_>>()
    );
    let mut hm: HashMap<&str, HashMap<i32, i32>> = HashMap::new();
    hm.entry("a").or_default().insert(1, 1);
    let mut hm2 = hm.clone();
    hm2.get_mut("a").unwrap().insert(1, 5);
    println!("19 {:?} {:?}", hm["a"][&1], hm2["a"][&1]);
    let vals: Vec<Vec<i32>> = m
        .values()
        .cloned()
        .map(|mut v| {
            v.push(0);
            v
        })
        .collect();
    println!("20 {:?} {:?}", m, vals);
    let mut o = m.values().max_by_key(|v| v.len()).cloned().unwrap();
    o.clear();
    println!("21 {:?}", m);
    let base = P {
        x: 1,
        tags: vec![1],
    };
    let mut nb = P {
        x: 2,
        ..base.clone()
    };
    nb.tags.push(2);
    println!("22 {:?} {:?}", base, nb);
    let sl = &ps[..1];
    let mut ow = sl.to_vec();
    ow[0].x = 99;
    let mut fr: Vec<P> = Vec::from(sl);
    fr[0].x = 98;
    println!("23 {:?} {} {}", ps[0].x, ow[0].x, fr[0].x);
}
