use std::io::*;

fn add(bit: &mut [u32], mut i: usize) {
    while i < bit.len() {
        bit[i] += 1;
        i += i & i.wrapping_neg();
    }
}

fn prefix(bit: &[u32], mut i: usize) -> u64 {
    let mut s = 0u64;
    while i > 0 {
        s += bit[i] as u64;
        i &= i - 1;
    }
    s
}

fn main() {
    let mut s = String::new();
    stdin().read_to_string(&mut s).unwrap();
    let mut tok = s.split_whitespace();
    let t: usize = tok.next().unwrap().parse().unwrap();
    let mut answers = Vec::with_capacity(t);
    for _ in 0..t {
        let n: usize = tok.next().unwrap().parse().unwrap();
        let a: Vec<i32> = tok.by_ref().take(n).map(|x| x.parse().unwrap()).collect();
        let mut sorted = a.clone();
        sorted.sort_unstable();
        sorted.dedup();
        let mut bit = vec![0u32; sorted.len() + 1];
        let mut inv = 0u64;
        for (seen, &x) in a.iter().enumerate() {
            let r = sorted.binary_search(&x).unwrap() + 1;
            inv += seen as u64 - prefix(&bit, r);
            add(&mut bit, r);
        }
        answers.push(inv);
    }
    let text = answers.iter().map(|x| x.to_string()).collect::<Vec<_>>().join("\n");
    println!("{text}");
}
