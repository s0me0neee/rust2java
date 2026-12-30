fn show<T: std::fmt::Display>(x: T) -> String {
    format!("<{}>", x)
}
fn dbg<T: std::fmt::Debug>(x: T) -> String {
    format!("<{:?}>", x)
}
fn main() {
    for x in [
        0.0001f32,
        0.00009999f32,
        1e16f32,
        9.9e15f32,
        1.5,
        -0.0,
        1e-7,
        16777216.0,
        0.1,
        f32::MAX,
        f32::MIN_POSITIVE,
    ] {
        println!(
            "{} {:?} {:e} {:.3} {:.2e} {} {}",
            x,
            x,
            x,
            x,
            x,
            show(x),
            dbg(x)
        );
    }
    for x in [
        0.0001f64,
        0.00009999,
        1e16,
        9.9e15,
        1.5,
        -0.0,
        1e-7,
        1e21,
        0.1,
        123456789.125,
        2.5,
        0.5,
    ] {
        println!(
            "{} {:?} {:e} {:.0} {:.2e} {} {}",
            x,
            x,
            x,
            x,
            x,
            show(x),
            dbg(x)
        );
    }
    println!("{} {}", show(f64::NAN), dbg(f64::NEG_INFINITY));
    println!(
        "{} {}",
        dbg(vec![1.0f32, 2.5]),
        dbg((1.0f64, 'c', "s", Some(2.0f32)))
    );
}
