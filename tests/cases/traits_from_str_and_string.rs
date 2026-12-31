#[derive(Debug, Clone, PartialEq)]
struct Name(String);
impl From<String> for Name {
    fn from(s: String) -> Self {
        Name(s)
    }
}
impl From<&str> for Name {
    fn from(s: &str) -> Self {
        Name(s.to_string())
    }
}
impl From<char> for Name {
    fn from(c: char) -> Self {
        Name(c.to_string())
    }
}
fn hi(n: impl Into<Name>) -> usize {
    n.into().0.len()
}
fn main() {
    let a: Name = "ab".into();
    let b = Name::from(String::from("cde"));
    let c: Name = 'x'.into();
    let v: Vec<Name> = vec!["p", "q"].into_iter().map(Into::into).collect();
    let w: Vec<Name> = vec!["p", "q"].into_iter().map(Name::from).collect();
    println!(
        "{a:?} {b:?} {c:?} {v:?} {} {} {}",
        w.len(),
        hi("abc"),
        hi(String::new())
    );
}
