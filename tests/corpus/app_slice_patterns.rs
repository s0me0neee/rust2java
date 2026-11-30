#[derive(Debug)]
enum Cmd {
    Move { dx: i32, dy: i32 },
    Say(String),
    Repeat(u32, Box<Cmd>),
    Stop,
}

fn summarize(v: &[i32]) -> String {
    match v {
        [] => "empty".to_string(),
        [x] => format!("one: {}", x),
        [first, second] => format!("pair: {} {}", first, second),
        [first, .., last] if first == last => format!("bookends {} (len {})", first, v.len()),
        [first, rest @ ..] => format!("{} then {} more, sum {}", first, rest.len(), rest.iter().sum::<i32>()),
    }
}

fn classify(n: i64) -> &'static str {
    match n {
        i64::MIN..=-1 => "negative",
        0 => "zero",
        x @ 1..=9 if x % 2 == 0 => "small even",
        1..=9 => "small odd",
        10 | 20 | 30 => "round",
        _ => "big",
    }
}

fn run(cmd: &Cmd, pos: &mut (i32, i32), log: &mut Vec<String>) {
    match cmd {
        Cmd::Move { dx: 0, dy: 0 } => log.push("noop".into()),
        Cmd::Move { dx, dy } => {
            pos.0 += dx;
            pos.1 += dy;
            log.push(format!("at {:?}", pos));
        }
        Cmd::Say(s) if s.is_empty() => log.push("...".into()),
        Cmd::Say(s) => log.push(format!("says {}", s)),
        Cmd::Repeat(0, _) => {}
        Cmd::Repeat(n, inner) => {
            for _ in 0..*n {
                run(inner, pos, log);
            }
        }
        Cmd::Stop => log.push("stop".into()),
    }
}

fn main() {
    for v in [vec![], vec![7], vec![1, 2], vec![4, 0, 4], vec![5, 1, 2, 3]] {
        println!("{}", summarize(&v));
    }
    let labels: Vec<_> = [-5, 0, 4, 7, 20, 99].iter().map(|&n| classify(n)).collect();
    println!("{:?}", labels);

    let program = vec![
        Cmd::Say("hi".into()),
        Cmd::Move { dx: 0, dy: 0 },
        Cmd::Repeat(3, Box::new(Cmd::Move { dx: 1, dy: -2 })),
        Cmd::Say(String::new()),
        Cmd::Repeat(0, Box::new(Cmd::Stop)),
        Cmd::Stop,
    ];
    let mut pos = (0, 0);
    let mut log = Vec::new();
    for c in &program {
        run(c, &mut pos, &mut log);
    }
    println!("{}", log.join("; "));
    if let [Cmd::Say(first), .., Cmd::Stop] = program.as_slice() {
        println!("starts by saying {:?} and ends with stop", first);
    }
    let pairs = [(1, 'a'), (2, 'b'), (3, 'c')];
    for &(n, c) in pairs.iter().rev() {
        let tag = match (n % 2, c) {
            (0, _) => "even".to_string(),
            (_, 'a'..='b') => format!("odd-{}", c),
            _ => "other".to_string(),
        };
        print!("{} ", tag);
    }
    println!();
}
