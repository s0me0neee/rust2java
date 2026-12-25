trait Show {
    fn show(&self) -> String;
}
impl Show for i8 {
    fn show(&self) -> String {
        format!("i8 {self}")
    }
}
impl Show for i16 {
    fn show(&self) -> String {
        format!("i16 {self}")
    }
}
impl Show for i64 {
    fn show(&self) -> String {
        format!("i64 {self}")
    }
}
impl Show for f32 {
    fn show(&self) -> String {
        format!("f32 {self}")
    }
}
impl Show for String {
    fn show(&self) -> String {
        format!("str {self}")
    }
}
fn each<T: Show>(t: T) -> String {
    t.show()
}
fn main() {
    let v: Vec<Box<dyn Show>> = vec![
        Box::new(5i8),
        Box::new(6i16),
        Box::new(7i64),
        Box::new(1.5f32),
        Box::new(String::from("x")),
    ];
    println!(
        "{}",
        v.iter().map(|x| x.show()).collect::<Vec<_>>().join(" ")
    );
    println!("{} {} {}", each(5i8), each(6i16), each(8i64));
    let r: &dyn Show = &9i8;
    println!("{}", r.show());
    let a: [&dyn Show; 2] = [&1i16, &2i64];
    println!("{} {}", a[0].show(), a[1].show());
    let k = 3i8;
    println!("{} {}", each(k), each(k as i64 + 1));
}
