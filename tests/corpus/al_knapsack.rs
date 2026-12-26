use std::collections::HashMap;

#[derive(Debug, Clone)]
struct Item {
    name: &'static str,
    weight: usize,
    value: u64,
}

fn zero_one(items: &[Item], capacity: usize) -> (u64, Vec<&'static str>) {
    let mut table = vec![vec![0u64; capacity + 1]; items.len() + 1];
    for (i, item) in items.iter().enumerate() {
        for w in 0..=capacity {
            table[i + 1][w] = table[i][w];
            if w >= item.weight {
                let with = table[i][w - item.weight] + item.value;
                table[i + 1][w] = table[i + 1][w].max(with);
            }
        }
    }
    let mut picked = vec![];
    let mut w = capacity;
    for i in (0..items.len()).rev() {
        if table[i + 1][w] != table[i][w] {
            picked.push(items[i].name);
            w -= items[i].weight;
        }
    }
    picked.reverse();
    (table[items.len()][capacity], picked)
}

fn unbounded(items: &[Item], capacity: usize) -> u64 {
    let mut best = vec![0; capacity + 1];
    for w in 1..=capacity {
        best[w] = items
            .iter()
            .filter(|i| i.weight <= w)
            .map(|i| best[w - i.weight] + i.value)
            .max()
            .unwrap_or(0);
    }
    best[capacity]
}

fn fractional(items: &[Item], capacity: usize) -> f64 {
    let mut sorted: Vec<&Item> = items.iter().collect();
    sorted.sort_by(|a, b| {
        let ra = a.value as f64 / a.weight as f64;
        let rb = b.value as f64 / b.weight as f64;
        rb.partial_cmp(&ra).unwrap().then_with(|| a.name.cmp(b.name))
    });
    let mut left = capacity as f64;
    let mut total = 0.0;
    for item in sorted {
        let take = left.min(item.weight as f64);
        total += take * item.value as f64 / item.weight as f64;
        left -= take;
        if left <= 0.0 {
            break;
        }
    }
    total
}

fn change(coins: &[u32], amount: u32, memo: &mut HashMap<u32, Option<Vec<u32>>>) -> Option<Vec<u32>> {
    if amount == 0 {
        return Some(vec![]);
    }
    if let Some(known) = memo.get(&amount) {
        return known.clone();
    }
    let mut best: Option<Vec<u32>> = None;
    for &c in coins.iter().filter(|&&c| c <= amount) {
        if let Some(mut rest) = change(coins, amount - c, memo) {
            rest.push(c);
            if best.as_ref().map_or(true, |b| rest.len() < b.len()) {
                best = Some(rest);
            }
        }
    }
    memo.insert(amount, best.clone());
    best
}

fn subset_sums(nums: &[i32], target: i32) -> Vec<Vec<i32>> {
    fn go(nums: &[i32], target: i32, chosen: &mut Vec<i32>, out: &mut Vec<Vec<i32>>) {
        if target == 0 && !chosen.is_empty() {
            out.push(chosen.clone());
        }
        for (i, &n) in nums.iter().enumerate() {
            if n > target || (i > 0 && nums[i - 1] == n) {
                continue;
            }
            chosen.push(n);
            go(&nums[i + 1..], target - n, chosen, out);
            chosen.pop();
        }
    }
    let mut sorted = nums.to_vec();
    sorted.sort();
    let mut out = vec![];
    go(&sorted, target, &mut Vec::new(), &mut out);
    out
}

fn longest_common<T: PartialEq + Clone>(a: &[T], b: &[T]) -> Vec<T> {
    let mut dp = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for (i, x) in a.iter().enumerate() {
        for (j, y) in b.iter().enumerate() {
            dp[i + 1][j + 1] = if x == y { dp[i][j] + 1 } else { dp[i][j + 1].max(dp[i + 1][j]) };
        }
    }
    let (mut i, mut j) = (a.len(), b.len());
    let mut out = Vec::new();
    while i > 0 && j > 0 {
        if a[i - 1] == b[j - 1] {
            out.push(a[i - 1].clone());
            i -= 1;
            j -= 1;
        } else if dp[i - 1][j] >= dp[i][j - 1] {
            i -= 1;
        } else {
            j -= 1;
        }
    }
    out.into_iter().rev().collect()
}

fn main() {
    let items = vec![
        Item { name: "tent", weight: 5, value: 60 },
        Item { name: "stove", weight: 3, value: 50 },
        Item { name: "rope", weight: 4, value: 70 },
        Item { name: "lamp", weight: 2, value: 30 },
    ];
    for cap in [0, 1, 5, 8, 14, 20] {
        let (value, names) = zero_one(&items, cap);
        println!("{cap:>2}: {value:>3} {names:?} unbounded {} fractional {:.1}", unbounded(&items, cap), fractional(&items, cap));
    }
    let mut memo = HashMap::new();
    for amount in [0, 6, 11, 63, 3] {
        println!("{amount}: {:?}", change(&[4, 5, 9], amount, &mut memo));
    }
    println!("{:?}", subset_sums(&[3, 1, 2, 5, 2, 4], 7));
    let a: Vec<char> = "programming".chars().collect();
    let b: Vec<char> = "gaming room".chars().collect();
    println!("{:?}", longest_common(&a, &b).iter().collect::<String>());
    println!("{:?}", longest_common(&["a", "b", "c"], &["x", "b", "c", "a"]));
}
