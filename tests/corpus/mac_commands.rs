macro_rules! commands {
    ($enum_name:ident { $($variant:ident => $text:literal),+ $(,)? }) => {
        #[derive(Debug, Clone, Copy, PartialEq)]
        enum $enum_name { $($variant),+ }

        impl $enum_name {
            fn parse(s: &str) -> Option<$enum_name> {
                match s {
                    $($text => Some($enum_name::$variant),)+
                    _ => None,
                }
            }
            fn all() -> Vec<$enum_name> {
                vec![$($enum_name::$variant),+]
            }
            fn text(&self) -> &'static str {
                match self {
                    $($enum_name::$variant => $text,)+
                }
            }
        }
    };
}

commands!(Op { Push => "push", Pop => "pop", Add => "add", Dup => "dup" });

fn run(prog: &str) -> Result<Vec<i64>, String> {
    let mut stack: Vec<i64> = Vec::new();
    for tok in prog.split_whitespace() {
        if let Ok(n) = tok.parse::<i64>() {
            stack.push(n);
            continue;
        }
        let op = Op::parse(tok).ok_or(format!("unknown `{tok}`"))?;
        match op {
            Op::Push => stack.push(0),
            Op::Pop => {
                stack.pop().ok_or("pop on empty")?;
            }
            Op::Add => {
                let b = stack.pop().ok_or("add needs two")?;
                let a = stack.pop().ok_or("add needs two")?;
                stack.push(a + b);
            }
            Op::Dup => {
                let top = *stack.last().ok_or("dup on empty")?;
                stack.push(top);
            }
        }
    }
    Ok(stack)
}

fn main() {
    let names: Vec<&str> = Op::all().iter().map(|o| o.text()).collect();
    println!("ops: {}", names.join(","));
    for prog in ["1 2 add dup add", "5 pop pop", "3 mul", "push 4 add"] {
        match run(prog) {
            Ok(s) => println!("{prog:<16} => {:?}", s),
            Err(e) => println!("{prog:<16} !! {e}"),
        }
    }
    println!("{:?} {}", Op::parse("dup"), Op::Add == Op::parse("add").unwrap());
}
