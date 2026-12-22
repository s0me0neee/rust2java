fn compose<A, B, C>(f: impl Fn(A) -> B, g: impl Fn(B) -> C) -> impl Fn(A) -> C {
    move |x| g(f(x))
}

fn make_counter(step: i32) -> impl FnMut() -> i32 {
    let mut n = 0;
    move || {
        n += step;
        n
    }
}

fn adders(ks: &[i32]) -> Vec<Box<dyn Fn(i32) -> i32>> {
    ks.iter().map(|&k| Box::new(move |x| x + k) as Box<dyn Fn(i32) -> i32>).collect()
}

fn apply_n(f: &dyn Fn(i32) -> i32, n: usize, x: i32) -> i32 {
    (0..n).fold(x, |acc, _| f(acc))
}

fn memo_fib() -> impl FnMut(u64) -> u64 {
    let mut cache = vec![0u64, 1];
    move |n| {
        while cache.len() as u64 <= n {
            let l = cache.len();
            cache.push(cache[l - 1] + cache[l - 2]);
        }
        cache[n as usize]
    }
}

fn main() {
    let inc_then_double = compose(|x: i32| x + 1, |x: i32| x * 2);
    let to_text = compose(inc_then_double, |x: i32| format!("<{x}>"));
    println!("{}", to_text(4));
    let mut c = make_counter(3);
    let firsts: Vec<i32> = (0..4).map(|_| c()).collect();
    println!("{:?} then {}", firsts, c());
    let fs = adders(&[1, 10, 100]);
    let results: Vec<i32> = fs.iter().map(|f| f(5)).collect();
    println!("{:?} {}", results, apply_n(&fs[1], 3, 0));
    let mut fib = memo_fib();
    println!("{} {} {}", fib(10), fib(50), fib(3));
    let mut log: Vec<String> = Vec::new();
    let mut record = |s: &str| log.push(s.to_uppercase());
    record("a");
    record("bc");
    println!("{:?}", log);
    let threshold = 3;
    let mut words = vec!["pear", "fig", "banana", "kiwi", "plum"];
    words.retain(|w| w.len() > threshold);
    words.sort_by(|a, b| b.len().cmp(&a.len()).then(a.cmp(b)));
    println!("{:?}", words);
}
