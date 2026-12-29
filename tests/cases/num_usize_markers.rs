const NIL: usize = usize::MAX;
struct Lim {
    max: Option<usize>,
    cap: usize,
}
fn take(v: &[u64], limit: usize) -> usize {
    let mut t = 0usize;
    let mut n = 0;
    for x in v {
        t += *x as usize;
        if t < limit {
            n += 1;
        }
    }
    n
}
fn find(v: &[i32], x: i32) -> usize {
    for (i, y) in v.iter().enumerate() {
        if *y == x {
            return i;
        }
    }
    NIL
}
fn main() {
    println!("{}", take(&[3_000_000_000, 3_000_000_000], usize::MAX));
    let at = find(&[1, 2, 3], 3);
    if at == NIL {
        println!("none");
    } else {
        println!("{at}");
    }
    let l = Lim {
        max: None,
        cap: usize::MAX,
    };
    println!("{} {}", l.max.unwrap_or(usize::MAX), 5 < l.cap);
    let m = [4usize, 2, 8].iter().fold(usize::MAX, |a, b| a.min(*b));
    println!("{m}");
    let mut dist = vec![usize::MAX; 3];
    dist[0] = 0;
    for i in 1..3 {
        let nd = dist[i - 1] + 2;
        if nd < dist[i] {
            dist[i] = nd;
        }
    }
    println!("{:?} {}", dist, dist[2]);
    let mut lo = isize::MAX;
    let mut hi = isize::MIN;
    for x in [3isize, -4, 9] {
        lo = lo.min(x);
        hi = hi.max(x);
    }
    println!("{lo} {hi} {}", hi - lo);
    let w = usize::MAX as f64;
    println!("{}", w > 1e19);
    let mut a = usize::MAX;
    a = a - 1;
    println!("{a}");
    let mut b = usize::MAX;
    b -= 1;
    println!("{b}");
    println!("{:x} {}", usize::MAX, usize::MAX.count_ones());
}
