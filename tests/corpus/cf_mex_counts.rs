use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;
use std::io::{stdin, Read};

fn mex(a: &[u32]) -> u32 {
    let present: BTreeSet<u32> = a.iter().copied().collect();
    (0..).find(|x| !present.contains(x)).unwrap()
}

fn prefix_mex(a: &[u32]) -> Vec<u32> {
    let mut seen = vec![false; a.len() + 2];
    let mut m = 0;
    a.iter()
        .map(|&x| {
            if (x as usize) < seen.len() {
                seen[x as usize] = true;
            }
            while seen[m] {
                m += 1;
            }
            m as u32
        })
        .collect()
}

fn main() {
    let mut s = String::new();
    stdin().read_to_string(&mut s).unwrap();
    let mut it = s.split_whitespace().map(|x| x.parse::<u32>().unwrap());
    let t = it.next().unwrap();
    let mut out = String::new();
    for _ in 0..t {
        let n = it.next().unwrap() as usize;
        let a: Vec<u32> = (&mut it).take(n).collect();
        let mut freq: HashMap<u32, usize> = HashMap::new();
        for &x in &a {
            *freq.entry(x).or_default() += 1;
        }
        let mut by_count: BTreeMap<usize, Vec<u32>> = BTreeMap::new();
        for (&v, &c) in &freq {
            by_count.entry(c).or_default().push(v);
        }
        for vs in by_count.values_mut() {
            vs.sort_unstable();
        }
        let (top_c, top_vs) = by_count.iter().next_back().unwrap();
        writeln!(out, "mex={} prefix={:?}", mex(&a), prefix_mex(&a)).unwrap();
        writeln!(out, "most frequent x{}: {:?}", top_c, top_vs).unwrap();
        let singles = by_count.get(&1).map_or(0, |v| v.len());
        write!(out, "singles={singles}").unwrap();
        out.push('\n');
    }
    print!("{out}");
}
