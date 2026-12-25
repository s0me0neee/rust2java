fn cost(n: u32, calls: &mut u32) -> u32 {
    *calls += 1;
    n % 7
}

fn main() {
    let mut calls = 0;
    println!("{:?}", (1..20u32).max_by_key(|&n| cost(n, &mut calls)));
    println!("{calls}");
    println!("{:?}", (1..20u32).min_by_key(|&n| cost(n, &mut calls)));
    println!("{calls}");
    let mut seen = Vec::new();
    let words = ["pear", "fig", "plum", "kiwi"];
    let longest = words.iter().max_by_key(|w| {
        seen.push(w.len());
        w.len()
    });
    println!("{longest:?} {seen:?}");
    println!("{:?}", words.iter().enumerate().min_by_key(|(i, w)| {
        seen.clear();
        (w.len(), 10 - i)
    }));
    println!("{}", seen.len());
}
