use std::error::Error;
use std::fmt;
use std::num::{ParseFloatError, ParseIntError};

#[derive(Debug)]
enum AppError {
    BadInt(ParseIntError),
    BadFloat(ParseFloatError),
    Empty,
    TooBig { value: i64, limit: i64 },
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AppError::BadInt(e) => write!(f, "bad int: {e}"),
            AppError::BadFloat(e) => write!(f, "bad float: {e}"),
            AppError::Empty => write!(f, "empty input"),
            AppError::TooBig { value, limit } => write!(f, "{value} > {limit}"),
        }
    }
}

impl Error for AppError {}

impl From<ParseIntError> for AppError {
    fn from(e: ParseIntError) -> Self {
        AppError::BadInt(e)
    }
}

impl From<ParseFloatError> for AppError {
    fn from(e: ParseFloatError) -> Self {
        AppError::BadFloat(e)
    }
}

fn parse_qty(s: &str) -> Result<i64, AppError> {
    let s = s.trim();
    if s.is_empty() {
        return Err(AppError::Empty);
    }
    let n: i64 = s.parse()?;
    if n > 100 {
        return Err(AppError::TooBig { value: n, limit: 100 });
    }
    Ok(n)
}

fn line_total(line: &str) -> Result<f64, AppError> {
    let (qty, price) = line.split_once('@').ok_or(AppError::Empty)?;
    let q = parse_qty(qty)?;
    let p: f64 = price.trim().parse()?;
    Ok(q as f64 * p)
}

fn batch(lines: &[&str]) -> Result<f64, Box<dyn Error>> {
    let mut sum = 0.0;
    for l in lines {
        sum += line_total(l)?;
    }
    if sum == 0.0 {
        return Err("nothing ordered".into());
    }
    Ok(sum)
}

fn main() {
    for line in ["3 @ 1.5", " 7@2", "x @ 1", "5 @ abc", "500 @ 1", "@ 2", "no-at"] {
        match line_total(line) {
            Ok(t) => println!("{line:>10} = {t}"),
            Err(e) => println!("{line:>10} ! {e}"),
        }
    }
    println!("{:?}", batch(&["1@2", "2@3"]).map(|v| v.round()));
    match batch(&["0@5"]) {
        Ok(v) => println!("ok {v}"),
        Err(e) => println!("err {e}"),
    }
    match batch(&["1@2", "q@1"]) {
        Ok(v) => println!("ok {v}"),
        Err(e) => println!("err {e} / is AppError: {}", e.downcast_ref::<AppError>().is_some()),
    }
    let all: Result<Vec<i64>, AppError> = ["4", "8", "15"].iter().map(|s| parse_qty(s)).collect();
    println!("{:?}", all.map(|v| v.iter().sum::<i64>()).unwrap_or(-1));
}
