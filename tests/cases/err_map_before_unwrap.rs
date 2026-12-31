use std::fmt;
#[derive(Debug)]
enum Bad {
    Num(String),
    Range(i32),
}
impl fmt::Display for Bad {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Bad::Num(s) => write!(f, "num {s}"),
            Bad::Range(n) => write!(f, "range {n}"),
        }
    }
}
struct Deg(i32);
fn deg(s: &str) -> Result<Deg, Bad> {
    s.parse()
        .map(|n| Deg(n))
        .map_err(|_| Bad::Num(s.to_string()))
}
fn small(s: &str) -> Result<Deg, Bad> {
    let d = deg(s)?;
    if d.0 > 360 {
        return Err(Bad::Range(d.0));
    }
    Ok(d)
}
fn half(s: &str) -> i32 {
    small(s)
        .map(|d| {
            let h = d.0 / 2;
            h * 10
        })
        .unwrap_or(-1)
}
fn third(s: &str) -> Option<i32> {
    small(s)
        .map(|d| {
            let h = d.0 / 3;
            h * 10
        })
        .ok()
}
fn good(s: &str) -> bool {
    small(s)
        .map(|d| {
            let e = d.0;
            e + 1
        })
        .is_ok()
}
fn named(s: &str) -> Result<i32, String> {
    let v = small(s).map(|d| d.0 * 2).map_err(|e| format!("<{e}>"))?;
    Ok(v + 1)
}
fn lost(s: &str) -> i32 {
    let x = s.parse::<i32>().map(|n| n + 1).unwrap_or_default();
    let y = s.parse::<i32>().map(|n| n + 1).unwrap_or_else(|_| 7);
    x * y
}
fn main() {
    for s in ["12", "x", "400", "90"] {
        match small(s) {
            Ok(d) => print!("{} ", d.0),
            Err(e) => print!("{e} "),
        }
        print!(
            "{} {} {} {} ",
            half(s),
            third(s).unwrap_or(-3),
            good(s),
            lost(s)
        );
        match named(s) {
            Ok(n) => println!("{n}"),
            Err(e) => println!("{e}"),
        }
    }
}
