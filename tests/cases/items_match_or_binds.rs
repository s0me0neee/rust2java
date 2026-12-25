#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Level {
    Low = 1,
    Mid = 5,
    High = 10,
}

enum Flow {
    Next(i32),
    Return(i32),
    Pair { left: i32, right: i32 },
}

fn value(f: Flow) -> i32 {
    match f {
        Flow::Next(v) | Flow::Return(v) | Flow::Pair { left: v, .. } => v * 2,
    }
}

fn describe(f: &Flow) -> String {
    match f {
        Flow::Next(v) | Flow::Return(v) if *v > 5 => format!("big {v}"),
        Flow::Next(v) => format!("next {v}"),
        Flow::Return(v) | Flow::Pair { right: v, .. } => format!("other {v}"),
    }
}

fn main() {
    println!("{} {} {}", value(Flow::Next(1)), value(Flow::Return(2)), value(Flow::Pair { left: 3, right: 4 }));
    for f in [Flow::Next(9), Flow::Next(1), Flow::Return(7), Flow::Return(2), Flow::Pair { left: 8, right: 9 }] {
        print!("{}; ", describe(&f));
    }
    println!();
    let mut levels = vec![Level::High, Level::Low, Level::Mid];
    levels.sort();
    println!("{levels:?} {:?} {}", levels.iter().max(), Level::Low < Level::Mid);
    println!("{:?} {}", Level::High.cmp(&Level::Mid), levels[2] as i32);
}
