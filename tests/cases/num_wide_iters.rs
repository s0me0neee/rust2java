fn main() {
    let v: Vec<usize> = vec![60_000, 70_000, 80_000];
    println!("{}", v.iter().map(|x| x * x).sum::<usize>());
    let s: usize = v.iter().map(|&x| x * 40_000).sum();
    println!("{s} {}", v.iter().product::<usize>());
    println!("{}", v.iter().fold(1, |a, x| a * x));
    println!(
        "{:?} {:?}",
        v.iter().map(|x| x * x).max(),
        v.iter().map(|x| x * x).collect::<Vec<_>>()
    );
    let big: Vec<usize> = (1..=5).map(|i| i * 1_000_000_000).collect();
    println!("{big:?} {}", big.iter().sum::<usize>());
    let idx: Vec<usize> = v.iter().map(|x| x * x % 3).collect();
    println!("{:?} {}", idx, v[idx[1]]);
    let area = |w: usize, h: usize| w * h;
    println!("{}", area(99_999, 99_999));
    println!(
        "{}",
        (0..100_000usize)
            .map(|i| i * 2)
            .filter(|i| i % 3 == 0)
            .sum::<usize>()
    );
}
