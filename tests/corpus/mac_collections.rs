use std::collections::BTreeMap;

macro_rules! square {
    ($x:expr) => {
        $x * $x
    };
}

macro_rules! max_of {
    ($x:expr) => { $x };
    ($x:expr, $($rest:expr),+) => {{
        let a = $x;
        let b = max_of!($($rest),+);
        if a > b { a } else { b }
    }};
}

macro_rules! btree {
    () => { BTreeMap::new() };
    ($($k:expr => $v:expr),+ $(,)?) => {{
        let mut m = BTreeMap::new();
        $(m.insert($k, $v);)+
        m
    }};
}

macro_rules! count {
    () => { 0usize };
    ($head:tt $($tail:tt)*) => { 1usize + count!($($tail)*) };
}

macro_rules! sum_all {
    ($($x:expr),*) => { 0 $(+ $x)* };
}

fn main() {
    let n = 7;
    println!("square {} {}", square!(n), square!(n + 1));
    println!("max {} {} {}", max_of!(3), max_of!(4, 9, 2), max_of!(-1, -5));
    let ages = btree! { "cat" => 3, "ant" => 1, "bee" => 2, };
    for (k, v) in &ages {
        println!("{k}: {v}");
    }
    let empty: BTreeMap<&str, i32> = btree!();
    println!("empty {} count {} {}", empty.len(), count!(a b c d), count!());
    println!("sum {} {}", sum_all!(1, 2, 3, 4), sum_all!());
    let words = vec!["x", "yy", "zzz"];
    let longest = words.iter().map(|w| w.len()).fold(0, |a, b| max_of!(a, b));
    println!("longest {longest} {}", stringify!(a + b * 2));
}
