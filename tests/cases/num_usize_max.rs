const K: usize = usize::MAX;
const J: isize = isize::MIN;
static T: usize = usize::MAX;
#[derive(Debug, Clone)]
struct Lim {
    max: usize,
    low: isize,
}
fn unlimited() -> usize {
    usize::MAX
}
fn show(n: usize) -> String {
    format!("n={n}")
}
fn main() {
    println!("{} {}", K, J);
    println!("{}", T);
    let big = usize::MAX;
    println!("{big}");
    let low = isize::MAX;
    println!("{low} {}", low - 1);
    let l = Lim {
        max: usize::MAX,
        low: isize::MIN,
    };
    println!("{} {}", l.max, l.low);
    println!("{:?}", l);
    println!("{}", unlimited());
    println!("{}", show(usize::MAX));
    println!("{:?}", Some(usize::MAX));
    println!("{:?}", vec![usize::MAX, 1]);
    let half = big / 2;
    println!("{half}");
    let mut best = usize::MAX;
    for x in [5usize, 3, 9] {
        if x < best {
            best = x;
        }
    }
    println!("{best}");
    let dist = [0usize, usize::MAX, 4];
    for d in dist {
        if d == usize::MAX {
            println!("-");
        } else {
            println!("{d}");
        }
    }
}
