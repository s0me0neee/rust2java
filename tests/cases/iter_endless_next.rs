use std::iter;
fn main() {
    let mut ids = 100..;
    println!("{:?} {:?}", ids.next(), ids.next());
    let mut next_id = (1..).map(|i| format!("id{i}"));
    let names: Vec<String> = ["a", "b"]
        .iter()
        .map(|n| format!("{n}-{}", next_id.next().unwrap()))
        .collect();
    println!("{:?} {:?}", names, next_id.next());
    let mut fib = iter::successors(Some((0u64, 1u64)), |&(a, b)| Some((b, a + b))).map(|p| p.0);
    println!(
        "{:?} {:?}",
        fib.next(),
        fib.by_ref().skip(3).take(4).collect::<Vec<_>>()
    );
    println!("{:?}", fib.next().is_some());
    let colors = ["red", "green"];
    let mut c = colors.iter().cycle();
    for i in 0..5 {
        print!("{i}{} ", c.next().unwrap());
    }
    println!();
    let mut n = 0;
    let mut gen_ = iter::from_fn(|| {
        n += 1;
        if n < 4 { Some(n * n) } else { None }
    });
    while let Some(x) = gen_.next() {
        print!("{x} ");
    }
    println!();
    let mut it = 1..=3;
    while let Some(x) = it.next() {
        print!("{x} ");
    }
    let mut evens = (0..).step_by(2);
    evens.next();
    println!("{:?}", evens.take(3).collect::<Vec<i32>>());
}
