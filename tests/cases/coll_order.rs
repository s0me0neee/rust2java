use std::collections::{BTreeMap, BTreeSet, BinaryHeap, HashMap, HashSet, VecDeque};

fn n(x: i32) -> i32 {
    print!("{x} ");
    x
}

fn u(x: usize) -> usize {
    print!("{x} ");
    x
}

fn s(x: &str) -> String {
    print!("{x} ");
    x.to_string()
}

fn main() {
    println!("{:?}", vec![n(1), n(2), n(3)].len());
    println!("{:?}", vec![n(1); u(2)]);
    println!("{:?}", vec![n(3), n(1)].contains(&n(1)));
    println!("{:?}", vec![n(1), n(2)].get(u(1)).copied());
    println!("{:?}", vec![n(1), n(2)].get(u(5)).copied().unwrap_or(n(8)));
    println!("{:?}", vec![n(1), n(2)][u(1)]);
    println!("{:?}", vec![n(1), n(2)].iter().position(|x| *x == n(2)));
    println!("{:?}", vec![n(1), n(2), n(3)][u(1)..u(2)].to_vec());
    println!("{:?}", vec![n(1), n(2), n(3)].iter().skip(u(1)).take(u(1)).sum::<i32>());
    println!("{:?}", vec![n(1), n(2)].iter().fold(n(9), |a, b| a + b));
    println!("{:?}", vec![n(1), n(2)].into_iter().chain(vec![n(3)]).collect::<Vec<_>>());
    println!("{:?}", vec![n(1), n(2)].into_iter().zip(vec![n(3), n(4)]).collect::<Vec<_>>());
    println!("{:?}", vec![n(1), n(5), n(7)].binary_search(&n(5)));
    println!("{:?}", vec![vec![n(1)], vec![n(2)]].concat());
    println!("{:?}", vec![s("a"), s("b")].join(&s("-")));
    println!("{:?}", [n(1), n(2), n(3)].windows(u(2)).count());
    println!("{:?}", [n(1), n(2), n(3)].chunks(u(2)).count());
    println!("{:?}", [n(1), n(2), n(3)].starts_with(&[n(1)]));
    println!("{:?}", [n(1), n(2), n(3)].split_at(u(1)).1.len());
    println!("{:?}", BTreeMap::from([(n(1), n(2))]).get(&n(1)).copied());
    println!("{:?}", HashMap::from([(n(1), n(2))]).contains_key(&n(1)));
    println!("{:?}", BTreeMap::from([(n(1), n(2))]).range(n(0)..n(5)).count());
    println!("{:?}", HashSet::from([n(1), n(2)]).contains(&n(2)));
    println!("{:?}", BTreeSet::from([n(1), n(2)]).range(n(2)..).next().copied());
    println!("{:?}", BTreeSet::from([n(1), n(2)]).union(&BTreeSet::from([n(3)])).count());
    println!("{:?}", VecDeque::from([n(1), n(2)]).get(u(1)).copied());
    println!("{:?}", BinaryHeap::from([n(1), n(2)]).peek().copied());
    println!("{:?}", (n(1)..n(4)).collect::<Vec<_>>());
    println!("{:?}", (n(1)..=n(4)).contains(&n(3)));
    println!("{:?}", (n(1)..n(9)).step_by(u(3)).collect::<Vec<_>>());
    println!("{:?}", (n(1)..n(4)).rev().map(|x| x * n(2)).collect::<Vec<_>>());
    println!("{:?}", std::iter::repeat_n(n(1), u(2)).collect::<Vec<_>>());
    println!("{:?}", std::iter::successors(Some(n(1)), |x| (*x < n(4)).then_some(x * 2)).collect::<Vec<_>>());
    println!("{:?}", vec![n(3), n(1)].iter().max_by_key(|x| (**x - n(2)).abs()).copied());
    println!("{:?}", vec![n(3), n(1)].iter().min_by(|a, b| a.cmp(b)).copied());
}
