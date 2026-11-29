struct Fib {
    a: u64,
    b: u64,
}

impl Iterator for Fib {
    type Item = u64;
    fn next(&mut self) -> Option<u64> {
        let r = self.a;
        self.a = self.b;
        self.b += r;
        Some(r)
    }
}

fn fib() -> Fib {
    Fib { a: 0, b: 1 }
}

fn primes() -> impl Iterator<Item = u32> {
    (2u32..).filter(|n| (2..*n).take_while(|d| d * d <= *n).all(|d| n % d != 0))
}

fn main() {
    let even_fibs: Vec<u64> = fib().filter(|x| x % 2 == 0).take_while(|&x| x < 1000).collect();
    println!("{:?}", even_fibs);
    println!("first 10 primes {:?}", primes().take(10).collect::<Vec<_>>());
    println!("100th prime {:?}", primes().nth(99));

    let nums = [3, 1, 4, 1, 5, 9, 2, 6, 5, 3, 5];
    let running: Vec<i32> = nums.iter().scan(0, |acc, &x| {
        *acc += x;
        Some(*acc)
    }).collect();
    println!("running {:?}", running);
    let after_big: Vec<_> = nums.iter().skip_while(|&&x| x < 5).step_by(2).collect();
    println!("after big, every other {:?}", after_big);
    let pairs: Vec<(usize, char)> = "abc".chars().enumerate().chain("xy".chars().enumerate().map(|(i, c)| (i + 10, c))).collect();
    println!("{:?}", pairs);
    let zipped: Vec<String> = nums.iter().zip(nums.iter().skip(1)).filter(|(a, b)| a < b).map(|(a, b)| format!("{}<{}", a, b)).collect();
    println!("rises {}", zipped.join(","));
    let window_max: Vec<i32> = nums.windows(3).map(|w| *w.iter().max().unwrap()).collect();
    println!("window max {:?}", window_max);
    let chunk_sums: Vec<i32> = nums.chunks(4).map(|c| c.iter().sum()).collect();
    println!("chunk sums {:?}", chunk_sums);

    let mut it = nums.iter().peekable();
    let mut groups: Vec<Vec<i32>> = Vec::new();
    while let Some(&x) = it.next() {
        let mut g = vec![x];
        while let Some(&&y) = it.peek() {
            if y > *g.last().unwrap() {
                g.push(y);
                it.next();
            } else {
                break;
            }
        }
        groups.push(g);
    }
    println!("ascending runs {:?}", groups);

    let parsed: Result<Vec<i32>, _> = "4,8,15,16,23,42".split(',').map(str::parse::<i32>).collect();
    println!("{:?}", parsed);
    let bad: Result<Vec<i32>, String> = "1,2,x".split(',').map(|s| s.parse::<i32>().map_err(|_| format!("bad {}", s))).collect();
    println!("{:?}", bad);
    let opt_sum: Option<i32> = [Some(1), Some(2), None].iter().copied().sum();
    println!("{:?} {:?}", opt_sum, [Some(1), Some(2)].into_iter().sum::<Option<i32>>());
    let (small, large): (Vec<i32>, Vec<i32>) = nums.iter().partition(|&&x| x < 4);
    println!("{:?} | {:?}", small, large);
    let pos = nums.iter().rposition(|&x| x == 5);
    let flat: Vec<char> = vec!["hi", "yo"].iter().flat_map(|s| s.chars()).rev().collect();
    println!("{:?} {:?} {}", pos, flat, nums.iter().map(|x| x.to_string()).collect::<Vec<_>>().concat());
    let prod: u64 = (1..=20u64).product();
    let (mn, mx) = nums.iter().fold((i32::MAX, i32::MIN), |(lo, hi), &x| (lo.min(x), hi.max(x)));
    println!("20! = {} min={} max={} any>8={} all>0={}", prod, mn, mx, nums.iter().any(|&x| x > 8), nums.iter().all(|&x| x > 0));
}
