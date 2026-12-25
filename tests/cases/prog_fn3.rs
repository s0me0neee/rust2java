struct Op {
    f: Box<dyn Fn(i64, i64, i64) -> i64>,
    name: &'static str,
}
fn each(v: &[(i32, i32, i32)], mut f: impl FnMut(i32, i32, i32)) {
    for &(a, b, c) in v {
        f(a, b, c);
    }
}
fn mul3(a: i64, b: i64, c: i64) -> i64 {
    a * b * c
}
fn quad<F: Fn(u8, u8, u8, u8) -> String>(f: F) -> String {
    f(1, 2, 3, 4)
}
fn main() {
    let ops = vec![
        Op {
            f: Box::new(|a, b, c| a + b + c),
            name: "sum",
        },
        Op {
            f: Box::new(mul3),
            name: "mul",
        },
    ];
    for o in &ops {
        println!("{} {}", o.name, (o.f)(2, 3, 4));
    }
    let mut total = 0;
    each(&[(1, 2, 3), (4, 5, 6)], |a, b, c| {
        total += a * b * c;
        println!("{a} {b} {c}");
    });
    println!("{total}");
    println!("{}", quad(|a, b, c, d| format!("{a}{b}{c}{d}")));
}
