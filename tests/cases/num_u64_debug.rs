use std::collections::*;
#[derive(Debug, Clone, PartialEq)]
struct R {
    id: u64,
    tag: Option<u64>,
}
#[derive(Debug)]
enum E {
    A(u64),
    B { x: u64 },
    C(Vec<u64>),
}
#[derive(Debug, Clone, Copy)]
struct W(u64);
fn main() {
    let big = u64::MAX - 1;
    println!(
        "{:?}",
        R {
            id: big,
            tag: Some(big)
        }
    );
    println!(
        "{:?} {:?} {:?}",
        E::A(big),
        E::B { x: big },
        E::C(vec![big, 1])
    );
    println!("{:?} {:?}", W(big), vec![W(big)]);
    let m: BTreeMap<u64, u64> = [(1, big), (big, 2)].into_iter().collect();
    println!("{:?}", m);
    println!("{:?} {:?}", vec![vec![big], vec![1]], Some(vec![big]));
    println!("{:?}", (big, 1));
    let s: BTreeSet<u64> = [big, 3].into_iter().collect();
    println!("{:?} {:?}", s, s.iter().next_back());
    let mut h = BinaryHeap::from(vec![3u64, big, 7]);
    println!("{:?} {:?}", h.pop(), h.pop());
    println!("{}", i128::MIN.checked_rem(-1).is_none());
}
