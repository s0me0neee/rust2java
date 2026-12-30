use std::fmt::Debug;
fn dbg<T: Debug>(x: T) -> String {
    format!("<{:?}>", x)
}
#[derive(Debug, Clone)]
struct P {
    a: i32,
    s: String,
}
#[derive(Debug)]
enum K {
    A,
    B(char),
}
fn main() {
    println!("{}", dbg((1.0f64, 'c', "s", Some(2.0f32))));
    println!("{}", dbg(vec![(1, "a", 'b'), (2, "c", 'd')]));
    let r: Result<&str, i32> = Ok("s");
    let e: Result<i32, String> = Err("bad".to_string());
    println!("{} {}", dbg(r), dbg(e));
    println!(
        "{} {} {}",
        dbg(P {
            a: 1,
            s: "x".into()
        }),
        dbg(K::A),
        dbg(vec![K::B('z')])
    );
    println!("{} {} {}", dbg(()), dbg((1, "two")), dbg(Some(Some('q'))));
}
