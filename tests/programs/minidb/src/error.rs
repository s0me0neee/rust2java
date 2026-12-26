use crate::value::Type;
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum DbError {
    Syntax { at: usize, message: String },
    NoTable(String),
    NoColumn { table: String, column: String },
    TypeMismatch { column: String, expected: Type, got: Type },
    Arity { expected: usize, got: usize },
    Exists(String),
}

impl fmt::Display for DbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DbError::Syntax { at, message } => write!(f, "syntax error at token {at}: {message}"),
            DbError::NoTable(t) => write!(f, "no table `{t}`"),
            DbError::NoColumn { table, column } => write!(f, "table `{table}` has no column `{column}`"),
            DbError::TypeMismatch { column, expected, got } => {
                write!(f, "column `{column}` is {expected}, not {got}")
            }
            DbError::Arity { expected, got } => write!(f, "expected {expected} values, got {got}"),
            DbError::Exists(t) => write!(f, "table `{t}` already exists"),
        }
    }
}

impl std::error::Error for DbError {}
