use std::fmt::{self, Debug, Display};
struct T(i32);
impl Display for T {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "T<{}>", self.0)
    }
}
fn join(xs: &[&dyn Display]) -> String {
    xs.iter()
        .map(|x| x.to_string())
        .collect::<Vec<_>>()
        .join(",")
}
fn log(k: &str, v: &dyn Debug) {
    println!("{k}={v:?} {:>6}|", format!("{v:?}"));
}
fn main() {
    println!("{}", join(&[&1, &2.0, &"s", &'c', &T(4), &true]));
    let v: Vec<Box<dyn Display>> = vec![Box::new(1.0), Box::new(T(2)), Box::new("x".to_string())];
    for x in &v {
        print!("{x} {x:>4};");
    }
    println!();
    log("a", &vec![1.0, 2.5]);
    log("b", &Some("q"));
    log("c", &(1, 'z'));
    let d: &dyn Debug = &"in";
    println!("{:?}", d);
}
