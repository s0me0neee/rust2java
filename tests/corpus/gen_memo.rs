use std::collections::HashMap;
use std::hash::Hash;

struct Memo<K, V> {
    cache: HashMap<K, V>,
    hits: u32,
    misses: u32,
}

impl<K: Hash + Eq + Clone, V: Clone> Memo<K, V> {
    fn new() -> Self {
        Memo { cache: HashMap::new(), hits: 0, misses: 0 }
    }

    fn get_or<F: FnOnce() -> V>(&mut self, k: K, f: F) -> V {
        if let Some(v) = self.cache.get(&k) {
            self.hits += 1;
            return v.clone();
        }
        self.misses += 1;
        let v = f();
        self.cache.insert(k, v.clone());
        v
    }
}

fn fib(n: u32, memo: &mut HashMap<u32, u128>) -> u128 {
    if n < 2 {
        return n as u128;
    }
    if let Some(&v) = memo.get(&n) {
        return v;
    }
    let v = fib(n - 1, memo) + fib(n - 2, memo);
    memo.insert(n, v);
    v
}

fn grid_paths(r: usize, c: usize, memo: &mut HashMap<(usize, usize), u64>) -> u64 {
    if r == 0 || c == 0 {
        return 1;
    }
    if let Some(v) = memo.get(&(r, c)) {
        return *v;
    }
    let v = grid_paths(r - 1, c, memo) + grid_paths(r, c - 1, memo);
    memo.insert((r, c), v);
    v
}

fn make_adder(n: i32) -> impl Fn(i32) -> i32 {
    move |x| x + n
}

fn compose<A, B, C>(f: impl Fn(A) -> B, g: impl Fn(B) -> C) -> impl Fn(A) -> C {
    move |x| g(f(x))
}

fn main() {
    let mut m = HashMap::new();
    println!("fib(90) = {}", fib(90, &mut m));
    println!("fib(150) = {}", fib(150, &mut m));
    let mut gm = HashMap::new();
    println!("paths 16x16 = {}", grid_paths(16, 16, &mut gm));

    let mut memo: Memo<String, usize> = Memo::new();
    for w in ["apple", "kiwi", "apple", "fig", "kiwi", "apple"] {
        let v = memo.get_or(w.to_string(), || w.chars().filter(|c| "aeiou".contains(*c)).count());
        print!("{}={} ", w, v);
    }
    println!("| hits={} misses={}", memo.hits, memo.misses);

    let ops: Vec<(&str, Box<dyn Fn(i32) -> i32>)> = vec![
        ("add5", Box::new(make_adder(5))),
        ("double", Box::new(|x| x * 2)),
        ("square_then_neg", Box::new(compose(|x: i32| x * x, |y: i32| -y))),
    ];
    for (name, op) in &ops {
        println!("{:<16}{:>5}", name, op(7));
    }
    let pipeline = ops.iter().fold(1, |acc, (_, op)| op(acc));
    println!("pipeline(1) = {}", pipeline);

    let mut counter = 0;
    let mut bump = || {
        counter += 3;
        counter
    };
    bump();
    bump();
    println!("counter {}", counter);
    let shout = compose(|s: &str| s.to_uppercase(), |s: String| format!("{}!", s));
    println!("{}", shout("hey"));
}
