mod errors {
    use std::fmt;
    #[derive(Debug, PartialEq)]
    pub enum AppError { Empty, Bad(i32) }
    impl fmt::Display for AppError {
        fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
            match self { AppError::Empty => write!(f, "empty"), AppError::Bad(n) => write!(f, "bad {n}") }
        }
    }
}
mod work {
    use super::errors::AppError;
    pub fn check(v: &[i32]) -> Result<i32, AppError> {
        let mut sum = 0;
        if v.is_empty() { return Err(AppError::Empty); }
        for &n in v { if n < 0 { return Err(AppError::Bad(n)); } sum += n; }
        Ok(sum)
    }
}
fn main() {
    for v in [vec![1, 2], vec![], vec![3, -4]] {
        match work::check(&v) {
            Ok(n) => println!("ok {n}"),
            Err(e) => println!("failed: {e} {}", e == errors::AppError::Empty),
        }
    }
    println!("{}", work::check(&[]).unwrap_or(-1));
}
