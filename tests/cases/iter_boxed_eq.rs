fn main() {
    let xs = vec![1000, 2000, 1000, 3000];
    let find = |t: i32| xs.iter().position(|&b| b == t);
    println!("{:?} {:?}", find(2000), find(5));
    let same = |a: i64, b: i64| a == b;
    println!("{} {}", same(100_000, 100_000), same(1, 2));
    let mut d = vec![500, 500, 700, 500];
    d.dedup_by(|a, b| a == b);
    println!("{d:?}");
    println!("{:?}", xs.iter().map(|x| xs.iter().filter(|y| *y == x).count()).collect::<Vec<_>>());
    let grid = vec![vec![300u16, 40000], vec![40000, 5]];
    let locate = |t: u16| grid.iter().enumerate().find_map(|(r, row)| {
        let c = row.iter().position(|&v| v == t)?;
        Some((r, c))
    });
    println!("{:?} {:?}", locate(40000), locate(9));
    println!("{}", xs.iter().any(|x| xs.iter().skip(1).all(|y| y != x)));
    println!("{:?}", xs.iter().max_by(|a, b| if a == b { std::cmp::Ordering::Equal } else { a.cmp(b) }));
    let eq: Box<dyn Fn(f64, f64) -> bool> = Box::new(|a, b| a == b);
    println!("{} {}", eq(1.5, 1.5), eq(f64::NAN, f64::NAN));
    let chars = |c: char| "aéz€".chars().filter(|x| *x == c).count();
    println!("{} {}", chars('€'), chars('q'));
}
