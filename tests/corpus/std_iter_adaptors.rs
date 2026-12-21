fn main() {
    let xs = [3, 1, 4, 1, 5, 9, 2, 6, 5, 3, 5];

    let pairs: Vec<i32> = xs.windows(2).map(|w| w[1] - w[0]).collect();
    println!("diffs {:?}", pairs);
    let sums: Vec<i32> = xs.chunks(3).map(|c| c.iter().sum()).collect();
    println!("chunk sums {:?}", sums);
    let exact: Vec<&[i32]> = xs.chunks_exact(4).collect();
    println!("exact {:?}", exact);
    let running: Vec<i32> = xs.iter().scan(0, |acc, &x| { *acc += x; Some(*acc) }).collect();
    println!("running {:?}", running);
    let until_big: Vec<i32> = xs.iter().scan(0, |acc, &x| { *acc += x; if *acc > 20 { None } else { Some(*acc) } }).collect();
    println!("until 20 {:?}", until_big);
    let evens: Vec<usize> = (0..20).step_by(3).collect();
    println!("step {:?}", evens);
    let rev_step: Vec<i32> = (0..10).rev().step_by(4).collect();
    println!("rev step {:?}", rev_step);

    let (small, big): (Vec<i32>, Vec<i32>) = xs.iter().partition(|&&x| x < 4);
    println!("small {:?} big {:?}", small, big);
    let pos = xs.iter().position(|&x| x == 9);
    let rpos = xs.iter().rposition(|&x| x == 5);
    println!("{:?} {:?}", pos, rpos);
    println!("{}", xs.iter().any(|&x| x > 8));
    println!("{}", xs.iter().all(|&x| x > 0));
    println!("{:?}", xs.iter().skip_while(|&&x| x < 5).take_while(|&&x| x != 6).collect::<Vec<_>>());
    println!("{:?}", xs.iter().max_by(|a, b| (*a % 4).cmp(&(*b % 4))));
    println!("{:?}", xs.iter().min_by_key(|&&x| (x - 5i32).abs()));
    println!("{:?}", xs.iter().rev().skip(2).nth(1));
    println!("{:?}", xs.iter().last());
    println!("{}", xs.iter().filter(|&&x| x == 5).count());

    let names = ["ann", "bob", "cy"];
    let ages = [31, 27, 45, 60];
    let joined: Vec<String> = names.iter().zip(ages.iter()).map(|(n, a)| format!("{n}={a}")).collect();
    println!("{}", joined.join(","));
    let (ns, as_): (Vec<&str>, Vec<i32>) = names.iter().copied().zip(ages).unzip();
    println!("{:?} {:?}", ns, as_);
    let chained: Vec<i32> = ages.iter().chain(xs.iter().take(2)).cloned().collect();
    println!("{:?}", chained);
    let flat: Vec<char> = names.iter().flat_map(|n| n.chars()).collect();
    println!("{}", flat.iter().collect::<String>());
    let nested = vec![vec![1, 2], vec![], vec![3]];
    let flattened: Vec<i32> = nested.into_iter().flatten().collect();
    println!("{:?}", flattened);
    let opts = [Some(1), None, Some(3)];
    let somes: Vec<i32> = opts.iter().flatten().copied().collect();
    println!("{:?}", somes);
    let cycled: Vec<&str> = names.iter().cycle().take(7).copied().collect();
    println!("{:?}", cycled);

    let mut it = xs.iter().peekable();
    let mut runs = Vec::new();
    while let Some(&x) = it.next() {
        let mut len = 1;
        while it.peek() == Some(&&x) {
            it.next();
            len += 1;
        }
        runs.push((x, len));
    }
    println!("{:?}", runs);

    let mut groups: Vec<(bool, Vec<i32>)> = Vec::new();
    for &x in &xs {
        let odd = x % 2 == 1;
        match groups.last_mut() {
            Some((k, g)) if *k == odd => g.push(x),
            _ => groups.push((odd, vec![x])),
        }
    }
    println!("{:?}", groups);

    let s: String = (b'a'..=b'e').map(|b| b as char).rev().collect();
    println!("{s}");
    let total = (1..=4).map(|i| i * i).fold(String::new(), |acc, x| if acc.is_empty() { x.to_string() } else { acc + "+" + &x.to_string() });
    println!("{total}");
    let found = (1..100).find_map(|n| if n * n > 300 { Some(n * n) } else { None });
    println!("{:?}", found);
    let mut sorted = xs.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    println!("{:?}", sorted);
    let eq = [1, 2, 3].iter().eq([1, 2, 3].iter());
    let lt = [1, 2].iter().lt([1, 3].iter());
    println!("{eq} {lt}");
    let sum_sq: i64 = xs.iter().map(|&x| x as i64).map(|x| x * x).sum();
    println!("{sum_sq}");
    let inspected: Vec<i32> = xs.iter().take(3).inspect(|x| print!("<{x}>")).map(|x| x * 10).collect();
    println!(" {:?}", inspected);
}
