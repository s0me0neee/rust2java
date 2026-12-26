use std::fmt;
#[derive(Debug, PartialEq)]
pub enum AppError { Empty, Bad(i32) }
impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self { AppError::Empty => write!(f, "empty"), AppError::Bad(n) => write!(f, "bad {n}") }
    }
}
