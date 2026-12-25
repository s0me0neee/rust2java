use std::collections::{BTreeSet, BinaryHeap, HashSet, VecDeque};

fn long(s: &&str) -> bool {
    s.len() > 2
}

fn main() {
    let mut pairs = vec![("a", 1), ("bb", 2), ("ccc", 3), ("d", 4)];
    pairs.retain(|(name, n)| name.len() > 1 || *n == 4);
    println!("{pairs:?}");
    let mut nums: Vec<i32> = (1..=10).collect();
    nums.retain(|&n| {
        let half = n / 2;
        if half == 2 {
            return true;
        }
        n % 3 == 0
    });
    println!("{nums:?}");
    let allowed: HashSet<i32> = HashSet::from([3, 4]);
    nums.retain(|n| allowed.contains(n));
    println!("{nums:?}");
    let mut words = vec!["to", "be", "not", "that"];
    words.retain(long);
    println!("{words:?}");
    let mut set: BTreeSet<(i32, char)> = BTreeSet::from([(1, 'x'), (2, 'y'), (3, 'x')]);
    set.retain(|&(n, c)| c == 'x' && n > 1);
    println!("{set:?}");
    let mut queue: VecDeque<(u8, bool)> = VecDeque::from([(1, true), (2, false), (3, true)]);
    queue.retain(|(_, keep)| *keep);
    println!("{queue:?}");
    let mut heap = BinaryHeap::from([5, 1, 8]);
    heap.extend([7, 2].iter().map(|n| n * 10));
    heap.extend(vec![6, 9]);
    heap.append(&mut BinaryHeap::from(vec![100]));
    println!("{:?} {}", heap.pop(), heap.len());
    println!("{:?}", heap.into_sorted_vec());
}
