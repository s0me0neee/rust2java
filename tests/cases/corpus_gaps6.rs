// Gaps found by the std_* corpus batch.
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap, HashSet, VecDeque};
use std::ops::Bound::{Excluded, Included, Unbounded};

struct P {
    name: String,
    score: u32,
}

#[derive(PartialEq)]
struct Pt(i32, i32);

fn half(n: i64) -> Result<i64, String> {
    if n % 2 == 0 { Ok(n / 2) } else { Err(format!("odd {n}")) }
}

fn main() {
    // (Bound, Bound) ranges and split_off on ordered collections
    let m: BTreeMap<u32, &str> = [(10, "a"), (25, "b"), (40, "c")].into_iter().collect();
    println!("{:?}", m.range((Excluded(10), Unbounded)).map(|(k, _)| *k).collect::<Vec<_>>());
    let mut s: BTreeSet<u32> = (1..=9).collect();
    println!("{:?}", s.range((Included(3), Excluded(6))).collect::<Vec<_>>());
    let tail = s.split_off(&7);
    println!("{:?} {:?}", s, tail);

    // deque rotate / retain
    let mut d: VecDeque<i32> = (1..=6).collect();
    d.rotate_left(2);
    d.rotate_right(1);
    d.retain(|x| x % 3 != 0);
    println!("{:?}", d);

    // Vec::swap_remove, String::remove / retain
    let mut v = vec![1, 2, 3, 4, 5];
    let r = v.swap_remove(1);
    println!("{r} {:?}", v);
    let mut t = String::from("hello world");
    let c = t.remove(0);
    t.retain(|ch| ch != 'o');
    println!("{c} {t}");

    // heap order from a nested Reverse in the element type
    let words = ["pear", "fig", "kiwi", "banana"];
    let mut h: BinaryHeap<(usize, Reverse<&str>)> = words.iter().map(|w| (w.len(), Reverse(*w))).collect();
    let mut order = Vec::new();
    while let Some((n, Reverse(w))) = h.pop() {
        order.push(format!("{w}{n}"));
    }
    println!("{}", order.join(" "));

    // runtime width of 0
    for (i, w) in ["a", "b"].iter().enumerate() {
        println!("[{:>width$}{}]", "", w, width = i * 2);
    }

    // binary_search_by_key on a usize key
    let ps = vec![P { name: "bo".into(), score: 1 }, P { name: "amy".into(), score: 2 }];
    println!("{:?}", ps.binary_search_by_key(&3, |p| p.name.len()).map(|i| ps[i].score));

    // set operators
    let a: HashSet<i32> = (1..=5).collect();
    let b: HashSet<i32> = (4..=8).collect();
    let mut both: Vec<i32> = (&a & &b).into_iter().collect();
    both.sort();
    let x: BTreeSet<char> = "hello".chars().collect();
    let y: BTreeSet<char> = "world".chars().collect();
    println!("{:?} {:?} {:?} {:?}", both, &x - &y, &x | &y, &x ^ &y);

    // Ok and Err mixed in one literal; or_else to a new error type
    let total: Result<i32, String> = [Ok(1), Err("first".to_string()), Ok(2)].into_iter().sum();
    let e: Result<i32, String> = Err("boom".into());
    let fixed = e.or_else(|_| Ok::<i32, u8>(0));
    let bad = fixed.and_then(|x| if x == 0 { Err(7u8) } else { Ok(x) });
    println!("{:?} {:?}", total, bad);

    // reading a `&mut` primitive bound by a pattern
    let mut groups: Vec<(bool, Vec<i32>)> = Vec::new();
    for x in [1, 3, 2, 4, 5] {
        match groups.last_mut() {
            Some((odd, g)) if *odd == (x % 2 == 1) => g.push(x),
            _ => groups.push((x % 2 == 1, vec![x])),
        }
    }
    println!("{:?}", groups);

    // `==` on a derived PartialEq struct, printed directly and through a let
    let same = Pt(1, 2) == Pt(1, 2);
    println!("{same} {}", Pt(1, 2) != Pt(2, 1));

    // assert_eq!/assert_ne! where one side's type comes only from the other
    assert_eq!(half(3), Err("odd 3".to_string()));
    assert_ne!(Ok(2), half(4).map(|x| x * 2));
    println!("asserts ok");
}
