fn parse(s: &str) -> Result<i32, String> {
    let (a, b) = s.split_once(',').ok_or_else(|| format!("bad {s}"))?;
    let a: i32 = a.trim().parse().map_err(|_| format!("bad start {a}"))?;
    let b: i32 = b.trim().parse().map_err(|_| format!("bad end {b}"))?;
    Ok(a + b)
}
fn main() {
    for s in ["1,2", "x,1", "1,y", "3"] {
        match parse(s) {
            Ok(v) => println!("{v}"),
            Err(e) => println!("{e}"),
        }
    }
}
