#[derive(Debug, Clone)]
enum F {
    Up,
    Dflt(String),
    Pad(usize),
}
enum Ev {
    Add(i32),
    Reset,
    Name { s: String },
}
fn main() {
    let mut best = 0;
    for e in [Some(3), None, Some(1), Some(8)] {
        match e {
            Some(n) if n > best => {
                best = n;
                println!("new {n}");
            }
            Some(n) => println!("old {n}"),
            None => println!("-"),
        }
    }
    let mut text = String::new();
    for f in [F::Dflt("d".into()), F::Up, F::Pad(4), F::Dflt("z".into())] {
        text = match f {
            F::Up => text.to_uppercase(),
            F::Dflt(d) if text.is_empty() => d.clone(),
            F::Dflt(_) => text,
            F::Pad(n) if n > text.len() => format!("{text:>n$}"),
            F::Pad(_) => text,
        };
        println!("[{text}]");
    }
    let mut total = 10;
    let mut names: Vec<String> = vec![];
    for e in [
        Ev::Add(5),
        Ev::Name { s: "a".into() },
        Ev::Add(50),
        Ev::Name { s: "a".into() },
        Ev::Reset,
        Ev::Add(1),
    ] {
        let r = match e {
            Ev::Add(n) if n > total => {
                total += 1;
                -1
            }
            Ev::Add(n) => {
                total -= n;
                total
            }
            Ev::Name { s } if names.contains(&s) => 0,
            Ev::Name { s } => {
                names.push(s);
                7
            }
            Ev::Reset => {
                total = 0;
                9
            }
        };
        println!("{r} {total}");
    }
    let mut i = 0;
    while i < 4 {
        match i % 3 {
            0 if i > 2 => println!("late"),
            0 => println!("zero"),
            k if k == i => println!("same"),
            _ => println!("other"),
        }
        i += 1;
    }
}
