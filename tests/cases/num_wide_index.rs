fn pick(v: &[char], seed: usize) -> char {
    v[seed * 31 % v.len()]
}
fn window(total: usize, n: usize) -> Vec<usize> {
    let step = total / n;
    (0..n).map(|i| i * step).collect()
}
fn bar(total: usize, max: usize) -> String {
    "#".repeat(total * 20 / max)
}
fn digits(mut n: usize) -> Vec<usize> {
    let mut d = vec![];
    while n > 0 {
        d.push(n % 10);
        n /= 10;
    }
    d.reverse();
    d
}
fn is_pal(n: usize) -> bool {
    let s = n.to_string();
    s == s.chars().rev().collect::<String>()
}
fn base(mut n: usize, b: usize) -> String {
    let ds: Vec<char> = "0123456789abcdef".chars().collect();
    let mut o = String::new();
    while n > 0 {
        o.insert(0, ds[n % b]);
        n /= b;
    }
    o
}
fn sieve(n: usize) -> Vec<usize> {
    let mut c = vec![true; n + 1];
    let mut p = vec![];
    for i in 2..=n {
        if c[i] {
            p.push(i);
            let mut j = i * i;
            while j <= n {
                c[j] = false;
                j += i;
            }
        }
    }
    p
}
fn hist(xs: &[usize], buckets: usize) -> Vec<usize> {
    let max = xs.iter().max().unwrap() + 1;
    let mut h = vec![0; buckets];
    for x in xs {
        h[x * buckets / max] += 1;
    }
    h
}
fn perms(n: usize) -> usize {
    (1..=n).product()
}
fn bits(mask: usize) -> Vec<usize> {
    (0..64).filter(|i| mask >> i & 1 == 1).collect()
}
fn main() {
    let cs: Vec<char> = "abcdefg".chars().collect();
    println!("{} {}", pick(&cs, 3), pick(&cs, 123_456_789));
    println!(
        "{:?} {}",
        window(9_000_000_000, 3),
        bar(3_000_000_000, 9_000_000_000)
    );
    println!(
        "{:?} {} {}",
        digits(perms(14)),
        is_pal(12_344_321 * 1),
        base(255 * 1_000_000_007, 16)
    );
    let p = sieve(100);
    println!(
        "{} {}",
        p.len(),
        p.iter().map(|x| x * x).filter(|x| x % 7 == 1).count()
    );
    println!("{:?}", hist(&[900_000_000, 5, 450_000_000], 4));
    println!("{:?} {:?}", bits(1 << 40 | 5), bits(9));
    let t: usize = p.iter().sum();
    let v = vec![0u8; t % 50];
    println!("{} {}", v.len(), &"x".repeat(60)[..t % 7]);
    let s = String::from("hello world");
    let k = s.len() * 7 / 3;
    println!("{} {:?}", k, s.chars().nth(k % s.len()));
    let sums: Vec<usize> = p.windows(2).map(|w| w[0] * w[1]).collect();
    println!("{} {:?}", sums.len(), sums.iter().max());
    let mut mat = vec![vec![1usize; 2]; 2];
    mat[0][1] = 1;
    mat[1][1] = 0;
    let mul = |a: &Vec<Vec<usize>>, b: &Vec<Vec<usize>>| -> Vec<Vec<usize>> {
        let mut r = vec![vec![0; 2]; 2];
        for i in 0..2 {
            for j in 0..2 {
                for k in 0..2 {
                    r[i][j] += a[i][k] * b[k][j];
                }
            }
        }
        r
    };
    let mut r = vec![vec![1, 0], vec![0, 1]];
    for _ in 0..70 {
        r = mul(&r, &mat);
    }
    println!("{}", r[0][1]);
    if let Some(i) = p.iter().position(|&x| x * x > 1000) {
        println!("{i} {}", p[i]);
    }
    println!(
        "{:>width$}|{:.prec$}",
        3_000_000_000usize * 2,
        1.23456,
        width = p[4],
        prec = p.len() % 4
    );
    let (q, r) = (perms(13) / 97, perms(13) % 97);
    println!("{q} {r} {}", cs[r % 7]);
    let label = match perms(13) {
        0 => "none",
        6_227_020_800 => "13!",
        1..=9 => "few",
        _ => "many",
    };
    println!("{label}");
}
