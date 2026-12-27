use std::num::ParseIntError;
#[derive(Debug)]
enum E {
    Parse(ParseIntError),
    TooBig { got: usize, max: usize },
    Empty,
}
impl From<ParseIntError> for E {
    fn from(e: ParseIntError) -> Self {
        E::Parse(e)
    }
}
impl std::fmt::Display for E {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            E::Parse(e) => write!(f, "parse: {e}"),
            E::TooBig { got, max } => write!(f, "{got} > {max}"),
            E::Empty => write!(f, "empty"),
        }
    }
}
#[derive(Debug, Clone, Copy)]
struct Item {
    qty: usize,
    price: usize,
}
fn item(s: &str) -> Result<Item, E> {
    let mut p = s.split('x');
    let q = p
        .next()
        .filter(|t| !t.is_empty())
        .ok_or(E::Empty)?
        .parse()?;
    let price = p.next().ok_or(E::Empty)?.trim().parse::<usize>()?;
    Ok(Item { qty: q, price })
}
fn total(lines: &[&str], max: usize) -> Result<usize, E> {
    let mut t = 0;
    for l in lines {
        let i = item(l)?;
        t += i.qty * i.price;
        if t > max {
            return Err(E::TooBig { got: t, max });
        }
    }
    Ok(t)
}
fn avg(items: &[Item]) -> f64 {
    let n = items.len();
    if n == 0 {
        return 0.0;
    }
    items.iter().map(|i| i.qty * i.price).sum::<usize>() as f64 / n as f64
}
fn main() {
    for (ls, m) in [
        ("100000x90000 3x4", 10_000_000_000),
        ("100000x99999 2x3", 9_000_000_000),
        ("x4", 1),
        ("7xq", 1),
    ] {
        match total(&ls.split(' ').collect::<Vec<_>>(), m) {
            Ok(t) => println!("ok {t}"),
            Err(e) => println!("err {e} {e:?}"),
        }
    }
    let items: Vec<Item> = ["50000x50000", "2x2"]
        .iter()
        .filter_map(|s| item(s).ok())
        .collect();
    println!("{:.2} {:?}", avg(&items), items);
    let sum: Result<usize, ParseIntError> = "4000000 5000000"
        .split(' ')
        .map(|x| x.parse::<usize>())
        .map(|r| r.map(|v| v * 1_000))
        .sum();
    println!("{sum:?}");
    let v: Result<Vec<usize>, _> = "1 2 z".split(' ').map(str::parse::<usize>).collect();
    println!("{}", v.is_err());
    let best = items.iter().map(|i| i.qty * i.price).max().unwrap_or(0);
    println!("{best} {}", best.saturating_sub(2_500_000_001));
    let mut sorted = items.clone();
    sorted.sort_by_key(|i| std::cmp::Reverse(i.qty * i.price));
    println!("{}", sorted[0].qty);
}
