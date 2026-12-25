use std::fmt::Display;
trait Describe {
    fn describe(&self) -> String;
    fn twice(&self) -> String {
        format!("{0}/{0}", self.describe())
    }
    fn tagged(&self, tag: &str, n: usize) -> String {
        format!("{tag}{n}:{}", self.twice())
    }
}
#[derive(Clone)]
struct Dog {
    name: String,
}
enum Shape {
    Sq(f64),
    Dot,
}
impl Describe for Dog {
    fn describe(&self) -> String {
        format!("dog {}", self.name)
    }
    fn twice(&self) -> String {
        "two dogs".into()
    }
}
impl Describe for Shape {
    fn describe(&self) -> String {
        match self {
            Shape::Sq(s) => format!("sq {s}"),
            Shape::Dot => "dot".into(),
        }
    }
}
impl Describe for i32 {
    fn describe(&self) -> String {
        format!("int {}", self)
    }
}
impl Describe for f64 {
    fn describe(&self) -> String {
        format!("float {:.1}", self)
    }
    fn twice(&self) -> String {
        "2f".into()
    }
}
impl Describe for String {
    fn describe(&self) -> String {
        format!("string {}", self)
    }
}
impl Describe for bool {
    fn describe(&self) -> String {
        if *self { "yes".into() } else { "no".into() }
    }
}
impl<T: Describe> Describe for Vec<T> {
    fn describe(&self) -> String {
        let parts: Vec<String> = self.iter().map(|x| x.describe()).collect();
        format!("[{}]", parts.join(", "))
    }
}
impl<T: Describe> Describe for Option<T> {
    fn describe(&self) -> String {
        match self {
            Some(x) => format!("some {}", x.describe()),
            None => "none".to_string(),
        }
    }
}
impl Describe for (i32, String) {
    fn describe(&self) -> String {
        format!("pair {} {}", self.0, self.1)
    }
}
fn show<T: Describe>(x: &T) -> String {
    x.describe()
}
fn show_impl(x: &impl Describe) -> String {
    x.twice()
}
fn show_dyn(x: &dyn Describe) -> String {
    x.tagged("t", 1)
}
fn longest<T>(xs: &[T]) -> String
where
    T: Describe,
{
    xs.iter()
        .map(|x| x.describe())
        .max_by_key(|s| s.len())
        .unwrap_or_default()
}
fn both<A: Describe, B: Describe + Display>(a: A, b: B) -> String {
    format!("{} & {} ({b})", a.describe(), b.describe())
}
struct Wrap<T: Describe> {
    inner: T,
}
impl<T: Describe> Wrap<T> {
    fn go(&self) -> String {
        format!("<{}>", self.inner.describe())
    }
}
fn make(k: i32) -> Box<dyn Describe> {
    match k {
        0 => Box::new(7),
        1 => Box::new(Dog { name: "rex".into() }),
        2 => Box::new("s".to_string()),
        _ => Box::new(1.5),
    }
}
fn main() {
    println!("{}", 5.describe());
    println!("{}", 5.twice());
    println!("{} {}", 2.5.twice(), 2.5.tagged("x", 3));
    println!("{}", show(&5));
    println!("{}", show(&"abc".to_string()));
    println!(
        "{}",
        show(&Dog {
            name: "fido".into()
        })
    );
    println!("{}", show(&vec![1, 2, 3]));
    println!("{}", show(&vec![Some(true), None]));
    println!("{}", show(&(1, "z".to_string())));
    println!("{} {}", show_impl(&3), show_impl(&Dog { name: "d".into() }));
    println!("{} {}", show_dyn(&3), show_dyn(&Shape::Sq(1.5)));
    println!("{}", longest(&[1, 200, 30]));
    println!("{}", both(Shape::Dot, 4.0));
    println!("{}", Wrap { inner: 9 }.go());
    println!(
        "{}",
        Wrap {
            inner: Dog { name: "w".into() }
        }
        .go()
    );
    let items: Vec<Box<dyn Describe>> = vec![
        Box::new(1),
        Box::new(2.5),
        Box::new("hey".to_string()),
        Box::new(Dog { name: "ace".into() }),
        Box::new(Shape::Dot),
        Box::new(vec![true]),
    ];
    for it in &items {
        println!("{} | {}", it.describe(), it.twice());
    }
    for k in 0..4 {
        println!("{}", make(k).describe());
    }
    println!("{}", Describe::describe(&8));
    println!("{}", <i32 as Describe>::describe(&9));
    let total: usize = items.iter().map(|i| i.describe().len()).sum();
    println!("{total}");
}
