use std::io::{self, Read};

fn lis_len(a: &[i64], strict: bool) -> usize {
    let mut tails: Vec<i64> = Vec::new();
    for &x in a {
        let pos = if strict {
            tails.partition_point(|&t| t < x)
        } else {
            tails.partition_point(|&t| t <= x)
        };
        if pos == tails.len() {
            tails.push(x);
        } else {
            tails[pos] = x;
        }
    }
    tails.len()
}

fn lis_seq(a: &[i64]) -> Vec<i64> {
    let n = a.len();
    let mut dp = vec![1usize; n];
    let mut prev = vec![None; n];
    for i in 0..n {
        for j in 0..i {
            if a[j] < a[i] && dp[j] + 1 > dp[i] {
                dp[i] = dp[j] + 1;
                prev[i] = Some(j);
            }
        }
    }
    let Some((mut at, _)) = dp.iter().enumerate().max_by_key(|&(i, &d)| (d, std::cmp::Reverse(i))) else {
        return vec![];
    };
    let mut seq = vec![a[at]];
    while let Some(p) = prev[at] {
        seq.push(a[p]);
        at = p;
    }
    seq.reverse();
    seq
}

fn main() {
    let mut buf = String::new();
    io::stdin().read_to_string(&mut buf).unwrap();
    for line in buf.lines().skip(1) {
        let a: Vec<i64> = line.split_whitespace().map(|x| x.parse().unwrap()).collect();
        println!(
            "{} {} {:?}",
            lis_len(&a, true),
            lis_len(&a, false),
            lis_seq(&a)
        );
    }
}
