pub fn encode(source: &str) -> String {
    let mut out = String::new();
    let mut chars = source.chars().peekable();
    while let Some(c) = chars.next() {
        let mut n = 1;
        while chars.next_if_eq(&c).is_some() {
            n += 1;
        }
        if n > 1 {
            out += &n.to_string();
        }
        out.push(c);
    }
    out
}

pub fn decode(source: &str) -> String {
    let mut out = String::new();
    let mut count = String::new();
    for c in source.chars() {
        if c.is_ascii_digit() {
            count.push(c);
        } else {
            let n: usize = if count.is_empty() { 1 } else { count.parse().unwrap() };
            out.extend(std::iter::repeat(c).take(n));
            count.clear();
        }
    }
    out
}

fn main() {
    let samples = ["", "XYZ", "AABBBCCCC", "WWWWWWWWWWWWBWWWWWWWWWWWWBBBWWWWWWWWWWWWWWWWWWWWWWWWB", "  hsqq qww  ", "aabbbcccc"];
    for s in samples {
        let e = encode(s);
        let d = decode(&e);
        println!("{:?} -> {:?} -> ok={}", s, e, d == s);
    }
    println!("{}", decode("12WB12W3B24WB"));
    let ratio = |s: &str| encode(s).len() as f64 / s.len().max(1) as f64;
    println!("{:.3} {:.3}", ratio(samples[3]), ratio(samples[1]));
}
