use std::collections::{BTreeMap, HashMap};
fn main() {
    let n = 80;
    let mut ways = vec![0usize; n + 1];
    ways[0] = 1;
    ways[1] = 1;
    for i in 2..=n {
        ways[i] = ways[i - 1] + ways[i - 2];
    }
    println!("{}", ways[n]);
    let a = [1_500_000_000usize, 1_400_000_000, 1_300_000_000];
    let mut pre = vec![0];
    for x in a {
        pre.push(pre[pre.len() - 1] + x);
    }
    println!("{pre:?} {}", pre[3] - pre[1]);
    let mut totals: BTreeMap<&str, usize> = BTreeMap::new();
    for (k, q, p) in [("a", 50_000, 60_000), ("b", 2, 3), ("a", 70_000, 70_000)] {
        *totals.entry(k).or_insert(0) += q * p;
    }
    println!(
        "{totals:?} {:?} {}",
        totals.get("a"),
        totals.values().sum::<usize>()
    );
    let mut memo: HashMap<usize, usize> = HashMap::new();
    fn fib(n: usize, memo: &mut HashMap<usize, usize>) -> usize {
        if n < 2 {
            return n;
        }
        if let Some(&v) = memo.get(&n) {
            return v;
        }
        let v = fib(n - 1, memo) + fib(n - 2, memo);
        memo.insert(n, v);
        v
    }
    println!("{}", fib(75, &mut memo));
    let pairs: Vec<(usize, usize)> = vec![(1, 90_000 * 90_000), (0, 5)];
    println!("{pairs:?} {}", a[pairs[0].0]);
    let mut grid = vec![vec![0usize; 20]; 20];
    for r in 0..20 {
        for c in 0..20 {
            grid[r][c] = if r == 0 || c == 0 {
                1
            } else {
                grid[r - 1][c] + grid[r][c - 1]
            };
        }
    }
    println!("{}", grid[19][19]);
}
