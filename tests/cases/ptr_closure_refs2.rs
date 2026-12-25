fn main() {
    struct Btn {
        on: Option<Box<dyn Fn(&mut String)>>,
    }
    let b = Btn {
        on: Some(Box::new(|s| s.push_str("hi"))),
    };
    let mut t = String::from("-");
    if let Some(f) = &b.on {
        f(&mut t);
    }
    println!("{t}");
    let ops: Vec<(&str, fn(&mut i32, i32))> =
        vec![("add", |a, b| *a += b), ("mul", |a, b| *a *= b)];
    let mut acc = 2;
    for (n, op) in &ops {
        op(&mut acc, 5);
        println!("{n} {acc}");
    }
}
