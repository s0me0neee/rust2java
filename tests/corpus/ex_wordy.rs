#[derive(Debug, PartialEq)]
enum WordyError {
    Unknown(String),
    Syntax,
}

fn answer(command: &str) -> Result<i32, WordyError> {
    let body = command
        .strip_prefix("What is")
        .and_then(|s| s.strip_suffix('?'))
        .ok_or_else(|| WordyError::Unknown(command.to_string()))?;
    let body = body.replace("multiplied by", "multiplied_by").replace("divided by", "divided_by");
    let mut tokens = body.split_whitespace();
    let mut acc: i32 = tokens
        .next()
        .ok_or(WordyError::Syntax)?
        .parse()
        .map_err(|_| WordyError::Syntax)?;
    while let Some(op) = tokens.next() {
        let rhs: i32 = match tokens.next() {
            Some(t) => t.parse().map_err(|_| WordyError::Syntax)?,
            None => return Err(WordyError::Syntax),
        };
        acc = match op {
            "plus" => acc + rhs,
            "minus" => acc - rhs,
            "multiplied_by" => acc * rhs,
            "divided_by" => acc.checked_div(rhs).ok_or(WordyError::Syntax)?,
            other => return Err(WordyError::Unknown(other.to_string())),
        };
    }
    Ok(acc)
}

fn main() {
    for q in [
        "What is 5?",
        "What is 1 plus 1?",
        "What is -3 plus 7 multiplied by -2?",
        "What is 25 divided by 5 minus 1?",
        "What is 52 cubed?",
        "What is 1 plus?",
        "Who is the President?",
        "What is 7 divided by 0?",
        "What is?",
    ] {
        match answer(q) {
            Ok(v) => println!("{q:<40} = {v}"),
            Err(e) => println!("{q:<40} ! {e:?}"),
        }
    }
}
