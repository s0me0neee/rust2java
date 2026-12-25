use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap, VecDeque};
thread_local! { static LOG: RefCell<Vec<String>> = RefCell::new(Vec::new()); }
fn main() {
    let rows = vec!["3,1,2", "9,8", "5,x,1"];
    let sums: Vec<Result<Vec<i32>, String>> = rows
        .iter()
        .map(|r| {
            r.split(',')
                .map(|p| p.parse::<i32>().map_err(|e| e.to_string()))
                .collect::<Result<Vec<i32>, String>>()
        })
        .collect();
    println!("{sums:?}");
    let opts: Vec<Option<Vec<u32>>> = rows
        .iter()
        .map(|r| {
            r.split(',')
                .map(|p| p.chars().next().and_then(|c| c.to_digit(10)))
                .collect()
        })
        .collect();
    println!("{opts:?}");
    let v = vec![vec![1, 2, 3, 4], vec![5, 6]];
    let rot: Vec<Vec<i32>> = v
        .iter()
        .map(|r| {
            let mut r = r.clone();
            r.rotate_left(1);
            r
        })
        .collect();
    println!("{rot:?}");
    let pairs: Vec<i32> = v
        .iter()
        .map(|r| {
            r.iter()
                .zip(rows.iter())
                .map(|(a, s)| a * s.len() as i32)
                .sum()
        })
        .collect();
    println!("{pairs:?}");
    let en: Vec<String> = rows
        .iter()
        .map(|r| {
            r.chars()
                .filter(|c| c.is_ascii_digit())
                .enumerate()
                .map(|(i, c)| format!("{i}{c}"))
                .collect::<Vec<_>>()
                .join("-")
        })
        .collect();
    println!("{en:?}");
    let pos: Vec<Option<usize>> = rows
        .iter()
        .map(|r| r.find(|c: char| c == '1' || c == '8'))
        .collect();
    println!("{pos:?}");
    let trimmed: Vec<&str> = rows
        .iter()
        .map(|r| r.trim_matches(|c: char| c.is_ascii_digit()))
        .collect();
    println!("{trimmed:?}");
    let bs: Vec<Result<usize, usize>> = [2, 7]
        .iter()
        .map(|x| vec![1, 2, 3].binary_search(x))
        .collect();
    println!("{bs:?}");
    let pp: Vec<usize> = v.iter().map(|r| r.partition_point(|x| *x < 3)).collect();
    println!("{pp:?}");
    let a: BTreeSet<i32> = [1, 2, 3].into();
    let common: Vec<Vec<i32>> = v
        .iter()
        .map(|r| {
            r.iter()
                .copied()
                .collect::<BTreeSet<i32>>()
                .intersection(&a)
                .copied()
                .collect()
        })
        .collect();
    println!("{common:?}");
    let mut dq: VecDeque<i32> = (0..6).collect();
    let mut step = |k: usize| {
        dq.rotate_left(k);
        dq.insert(1, 100 + k as i32);
        dq.len()
    };
    println!("{} {}", step(2), step(1));
    println!("{dq:?}");
    let drained: Vec<Vec<i32>> = v
        .clone()
        .into_iter()
        .map(|mut r| r.drain(1..).collect())
        .collect();
    println!("{drained:?}");
    let words: Vec<Vec<&str>> = rows
        .iter()
        .map(|r| r.split(|c: char| c == ',' || c == 'x').collect())
        .collect();
    println!("{words:?}");
    let cyc: Vec<String> = rows
        .iter()
        .map(|r| r.chars().filter(|c| *c != ',').cycle().take(5).collect())
        .collect();
    println!("{cyc:?}");
    let st: Vec<String> = rows
        .iter()
        .map(|r| r.chars().rev().step_by(2).collect())
        .collect();
    println!("{st:?}");
    let heaps: Vec<(i32, i32)> = v
        .iter()
        .map(|r| {
            let mut h: BinaryHeap<(i32, i32)> = r.iter().map(|x| (x % 3, *x)).collect();
            h.pop().unwrap()
        })
        .collect();
    println!("{heaps:?}");
    let note = |s: &str| LOG.with(|l| l.borrow_mut().push(s.to_string()));
    note("a");
    note("b");
    println!("{}", LOG.with(|l| l.borrow().join("+")));
    let mut m: BTreeMap<i32, i32> = BTreeMap::new();
    let mut add = |x: i32| m.extend(vec![(x, x * x), (x + 1, 0)]);
    add(3);
    add(7);
    println!("{m:?}");
}
