use std::io::{self, Read, Write};

const LOG: usize = 17;

struct Lca {
    up: Vec<[usize; LOG]>,
    depth: Vec<usize>,
}

impl Lca {
    fn build(children: &[Vec<usize>], root: usize) -> Self {
        let n = children.len();
        let mut up = vec![[root; LOG]; n];
        let mut depth = vec![0; n];
        let mut stack = vec![root];
        while let Some(u) = stack.pop() {
            for &v in &children[u] {
                depth[v] = depth[u] + 1;
                up[v][0] = u;
                for k in 1..LOG {
                    up[v][k] = up[up[v][k - 1]][k - 1];
                }
                stack.push(v);
            }
        }
        Lca { up, depth }
    }

    fn query(&self, mut a: usize, mut b: usize) -> usize {
        if self.depth[a] < self.depth[b] {
            std::mem::swap(&mut a, &mut b);
        }
        let diff = self.depth[a] - self.depth[b];
        for k in 0..LOG {
            if diff >> k & 1 == 1 {
                a = self.up[a][k];
            }
        }
        if a == b {
            return a;
        }
        for k in (0..LOG).rev() {
            if self.up[a][k] != self.up[b][k] {
                a = self.up[a][k];
                b = self.up[b][k];
            }
        }
        self.up[a][0]
    }

    fn dist(&self, a: usize, b: usize) -> usize {
        self.depth[a] + self.depth[b] - 2 * self.depth[self.query(a, b)]
    }
}

fn main() {
    let mut s = String::new();
    io::stdin().read_to_string(&mut s).unwrap();
    let nums: Vec<usize> = s.split_ascii_whitespace().map(|t| t.parse().unwrap()).collect();
    let n = nums[0];
    let mut children = vec![Vec::new(); n + 1];
    for v in 2..=n {
        children[nums[v - 1]].push(v);
    }
    let lca = Lca::build(&children, 1);
    let rest = &nums[n..];
    let q = rest[0];
    let out = io::stdout();
    let mut out = out.lock();
    for pair in rest[1..].chunks(2).take(q) {
        let (a, b) = (pair[0], pair[1]);
        writeln!(out, "lca({a},{b})={} dist={}", lca.query(a, b), lca.dist(a, b)).unwrap();
    }
}
