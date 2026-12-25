use std::collections::{BTreeMap, HashMap, VecDeque};
use std::fmt::Debug;

fn t<T: Debug>(x: T) -> T {
    print!("{x:?} ");
    x
}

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
    let mut v = vec![n(1), n(2), n(3)];
    v.insert(u(1), n(9));
    v.push(n(4));
    v.swap(u(0), u(2));
    v.truncate(u(4));
    v.extend(vec![n(5), n(6)]);
    v.extend_from_slice(&[n(7)]);
    v.resize(u(9), n(0));
    println!("{v:?} {}", v.remove(u(1)));
    println!("{:?} {v:?}", v.swap_remove(u(0)));
    println!("{:?} {v:?}", v.drain(u(1)..u(3)).collect::<Vec<_>>());
    println!("{:?} {v:?}", v.split_off(u(2)));
    v.splice(u(0)..u(1), [n(8), n(9)]);
    v.retain(|x| *x > n(1));
    v.fill(n(3));
    v[u(0)] = n(6);
    v[u(1)] += n(2);
    v.rotate_left(u(1));
    println!("{v:?}");
    let mut m: HashMap<i32, i32> = HashMap::new();
    println!("{:?}", m.insert(n(1), n(2)));
    println!("{:?}", m.insert(n(1), n(3)));
    *m.entry(n(1)).or_insert(n(5)) += n(4);
    *m.entry(n(2)).or_insert(n(5)) += n(4);
    *m.entry(n(3)).or_insert_with(|| n(7)) -= n(1);
    m.entry(n(3)).and_modify(|x| *x += 1).or_insert(n(0));
    println!("{:?} {:?} {:?}", m.get(&n(1)), m.get(&n(2)), m.get(&n(3)));
    println!("{:?} {}", m.remove(&n(1)), m.len());
    let mut b: BTreeMap<String, Vec<i32>> = BTreeMap::new();
    b.entry(s("k")).or_default().push(n(1));
    b.entry(s("k")).or_default().extend([n(2), n(3)]);
    println!("{b:?} {:?}", b.first_key_value());
    let mut q = VecDeque::new();
    q.push_back(n(1));
    q.push_front(n(2));
    q.insert(u(1), n(3));
    println!("{q:?} {:?}", q.remove(u(0)));
    let mut o = Some(n(1));
    println!("{:?} {:?} {:?}", o.replace(n(2)), o.take(), o.get_or_insert(n(6)));
    println!("{:?}", o.insert(n(7)));
    println!("{:?} {:?}", o.get_or_insert(n(6)), n(8));
    let mut full = Some(4);
    println!("{:?}", full.get_or_insert(n(6)));
    let mut x = n(1);
    let old = std::mem::replace(&mut x, n(2));
    let mut y = n(3);
    std::mem::swap(&mut x, &mut y);
    x += n(2) * n(3);
    println!("{x} {y} {old}");
    let mut text = s("ab");
    text.push_str(&s("cd"));
    text.insert(u(1), 'x');
    text.insert_str(u(0), &s("yy"));
    text.truncate(u(5));
    println!("{text} {:?} {}", text.pop(), text.remove(u(0)));
    let t3 = (n(1), s("m"), n(3));
    println!("{t3:?} {:?}", t((t3.0, n(5))));
    let mut grid = vec![vec![n(0); u(2)]; u(2)];
    grid[u(1)][u(0)] = n(5);
    grid[u(1)][u(1)] += n(6);
    println!("{grid:?}");
}
