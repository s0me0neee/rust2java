// Gaps found by the second cf_* corpus batch.
struct Tokens<'a> {
    it: std::str::SplitWhitespace<'a>,
}

impl<'a> Tokens<'a> {
    fn group(&mut self, n: usize) -> Vec<&'a str> {
        self.it.by_ref().take(n).collect()
    }
}

fn pull(it: &mut impl Iterator<Item = u32>, n: usize) -> u32 {
    it.by_ref().take(n).sum()
}

fn main() {
    // `by_ref().take(n)` / `(&mut it).take(n)` leave the rest of the iterator.
    let s = "3 1 2 3 2 4 5 9";
    let mut tok = s.split_whitespace();
    let n: usize = tok.next().unwrap().parse().unwrap();
    let a: Vec<i32> = tok.by_ref().take(n).map(|x| x.parse().unwrap()).collect();
    let mut it = tok.map(|x| x.parse::<u32>().unwrap());
    let m = it.next().unwrap() as usize;
    let b: Vec<u32> = (&mut it).take(m).collect();
    let rest: Vec<u32> = it.collect();
    println!("{:?} {:?} {:?}", a, b, rest);
    let mut t = Tokens { it: "a b c d e".split_whitespace() };
    let g1 = t.group(2);
    let g2 = t.group(5);
    println!("{:?} {:?}", g1, g2);
    let mut nums = vec![1u32, 2, 3, 4, 5].into_iter();
    let first = pull(&mut nums, 2);
    let second = pull(&mut nums, 10);
    println!("{first} {second}");

    // Std constants as patterns.
    for d in [usize::MAX, 3] {
        match d {
            usize::MAX => println!("max"),
            d => println!("{d}"),
        }
    }
    let x = i64::MIN;
    let what = match x {
        i64::MIN => "min",
        0 => "zero",
        _ => "other",
    };
    let y: u8 = 255;
    println!("{what} {}", matches!(y, u8::MAX));

    // A tuple in a `last_mut()` / `get_mut(i)` slot, through `match` and `let .. unwrap()`.
    let mut merged: Vec<(i32, i32)> = vec![];
    for (l, r) in [(1, 3), (2, 5), (7, 8), (8, 9), (20, 21)] {
        match merged.last_mut() {
            Some(last) if l <= last.1 + 1 => last.1 = last.1.max(r),
            _ => merged.push((l, r)),
        }
    }
    let q = merged.last_mut().unwrap();
    q.1 += 100;
    let i = 1;
    let w = merged.get_mut(i).unwrap();
    w.0 = -w.0;
    let f = merged.first_mut().expect("empty");
    f.0 -= 1;
    println!("{:?}", merged);
}
