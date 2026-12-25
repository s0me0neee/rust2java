use std::fmt;

struct Id(u32);
struct Name(String);
struct Tag<'a>(&'a str);
struct Wrap(f64);

impl fmt::Display for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}
impl fmt::Display for Name {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}
impl fmt::Display for Tag<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad(self.0)
    }
}
impl fmt::Display for Wrap {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "<{}>", self.0)
    }
}
#[derive(Debug, Clone, Copy)]
enum Color {
    Red,
    Green,
}

fn main() {
    println!("[{}] [{:>5}] [{:<5}]", Id(42), Id(42), Id(42));
    println!("[{}] [{:>5}] [{:<5}]", Name("ab".into()), Name("ab".into()), Name("ab".into()));
    println!("[{}] [{:>5}] [{:5}] [{:^5}] [{:.1}]", Tag("ab"), Tag("ab"), Tag("ab"), Tag("ab"), Tag("ab"));
    println!("[{}] [{:>9}]", Wrap(1.5), Wrap(1.5));
    println!("[{:>7?}] [{:<7?}]", Color::Red, Color::Green);
}
