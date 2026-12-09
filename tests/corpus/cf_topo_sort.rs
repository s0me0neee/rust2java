use std::collections::{BinaryHeap, VecDeque};
use std::cmp::Reverse;
use std::io::{self, BufRead};

fn kahn(n: usize, edges: &[(usize, usize)]) -> Option<Vec<usize>> {
    let mut adj = vec![vec![]; n];
    let mut indeg = vec![0; n];
    for &(u, v) in edges {
        adj[u].push(v);
        indeg[v] += 1;
    }
    let mut heap: BinaryHeap<Reverse<usize>> = (0..n).filter(|&v| indeg[v] == 0).map(Reverse).collect();
    let mut order = Vec::new();
    while let Some(Reverse(u)) = heap.pop() {
        order.push(u);
        for &v in &adj[u] {
            indeg[v] -= 1;
            if indeg[v] == 0 {
                heap.push(Reverse(v));
            }
        }
    }
    if order.len() == n { Some(order) } else { None }
}

fn longest_path(n: usize, edges: &[(usize, usize)], order: &[usize]) -> Vec<u32> {
    let mut dp = vec![0u32; n];
    let mut adj = vec![Vec::new(); n];
    for &(u, v) in edges {
        adj[u].push(v);
    }
    for &u in order {
        for &v in &adj[u] {
            dp[v] = dp[v].max(dp[u] + 1);
        }
    }
    dp
}

fn main() {
    let stdin = io::stdin();
    let mut lines = stdin.lock().lines().map(Result::unwrap);
    let mut queue: VecDeque<String> = VecDeque::new();
    while let Some(header) = lines.next() {
        let mut hs = header.split_whitespace().map(|x| x.parse::<usize>().unwrap());
        let (n, m) = (hs.next().unwrap(), hs.next().unwrap());
        let edges: Vec<(usize, usize)> = (0..m)
            .map(|_| {
                let l = lines.next().unwrap();
                let (a, b) = l.trim().split_once(' ').unwrap();
                (a.parse::<usize>().unwrap() - 1, b.parse::<usize>().unwrap() - 1)
            })
            .collect();
        match kahn(n, &edges) {
            Some(order) => {
                let dp = longest_path(n, &edges, &order);
                let pretty: Vec<String> = order.iter().map(|v| (v + 1).to_string()).collect();
                queue.push_back(format!("{} | depth {}", pretty.join(" "), dp.iter().max().unwrap()));
            }
            None => queue.push_back("IMPOSSIBLE".into()),
        }
    }
    for (i, s) in queue.iter().enumerate() {
        println!("#{}: {}", i + 1, s);
    }
}
