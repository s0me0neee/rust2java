type Parsed<'a, T> = Option<(T, &'a str)>;
fn digits<'a>() -> impl Fn(&'a str) -> Parsed<'a, i64> {
    |s| {
        let end = s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len());
        (end > 0).then(|| (s[..end].parse().unwrap(), &s[end..]))
    }
}
fn map<'a, A, B>(p: impl Fn(&'a str) -> Parsed<'a, A>, f: impl Fn(A) -> B) -> impl Fn(&'a str) -> Parsed<'a, B> {
    move |s| p(s).map(|(a, rest)| (f(a), rest))
}
fn pair<'a, A, B>(p: impl Fn(&'a str) -> Parsed<'a, A>, q: impl Fn(&'a str) -> Parsed<'a, B>) -> impl Fn(&'a str) -> Parsed<'a, (A, B)> {
    move |s| {
        let (a, rest) = p(s)?;
        let (b, rest) = q(rest)?;
        Some(((a, b), rest))
    }
}
fn ch<'a>(c: char) -> impl Fn(&'a str) -> Parsed<'a, char> {
    move |s| s.strip_prefix(c).map(|rest| (c, rest))
}
fn number(s: &str) -> Parsed<'_, i64> { map(pair(ch('-'), digits()), |(_, n)| -n)(s).or_else(|| digits()(s)) }
fn main() {
    println!("{:?} {:?} {:?}", number("12+3"), number("-7"), number("x"));
    println!("{:?}", pair(digits(), ch('%'))("50%!"));
    println!("{:?}", map(number, |n| n * 2)("21 left"));
}
