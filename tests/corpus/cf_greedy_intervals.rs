use std::io::{self, BufRead};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Seg {
    l: i32,
    r: i32,
}

fn max_disjoint(segs: &[Seg]) -> Vec<Seg> {
    let mut s = segs.to_vec();
    s.sort_by_key(|x| (x.r, x.l));
    let mut chosen = Vec::new();
    let mut end = i32::MIN;
    for x in s {
        if x.l > end {
            end = x.r;
            chosen.push(x);
        }
    }
    chosen
}

fn merge(segs: &[Seg]) -> Vec<(i32, i32)> {
    let mut s = segs.to_vec();
    s.sort();
    let mut out: Vec<(i32, i32)> = vec![];
    for Seg { l, r } in s {
        match out.last_mut() {
            Some(last) if l <= last.1 + 1 => last.1 = last.1.max(r),
            _ => out.push((l, r)),
        }
    }
    out
}

fn points_to_stab(segs: &[Seg]) -> usize {
    max_disjoint(segs).len()
}

fn main() {
    let segs: Vec<Seg> = io::stdin()
        .lock()
        .lines()
        .skip(1)
        .filter_map(|l| {
            let l = l.ok()?;
            let mut it = l.split_whitespace();
            Some(Seg { l: it.next()?.parse().ok()?, r: it.next()?.parse().ok()? })
        })
        .collect();
    let chosen = max_disjoint(&segs);
    println!("{} disjoint: {:?}", chosen.len(), chosen);
    let merged = merge(&segs);
    let covered: i64 = merged.iter().map(|&(l, r)| (r - l + 1) as i64).sum();
    println!("merged {:?} covering {}", merged, covered);
    println!("stab points: {}", points_to_stab(&segs));
    let widest = segs.iter().max_by(|a, b| (a.r - a.l).cmp(&(b.r - b.l)).then(b.l.cmp(&a.l))).unwrap();
    println!("widest {:?}", widest);
}
