pub mod executor;
mod lexer;

use crate::error::DbError;
use crate::table::Column;
use crate::value::{Type, Value};
use lexer::{lex, Token};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Op {
    Eq,
    Ne,
    Lt,
    Gt,
}

#[derive(Debug, Clone)]
pub enum Condition {
    Compare { column: String, op: Op, value: Value },
    And(Box<Condition>, Box<Condition>),
    Or(Box<Condition>, Box<Condition>),
}

#[derive(Debug)]
pub enum Statement {
    Create { table: String, columns: Vec<Column> },
    Insert { table: String, rows: Vec<Vec<Value>> },
    Select { table: String, columns: Option<Vec<String>>, filter: Option<Condition>, order: Option<(String, bool)>, limit: Option<usize> },
    Update { table: String, sets: Vec<(String, Value)>, filter: Option<Condition> },
    Delete { table: String, filter: Option<Condition> },
    Drop(String),
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    fn fail<T>(&self, message: impl Into<String>) -> Result<T, DbError> {
        Err(DbError::Syntax { at: self.pos + 1, message: message.into() })
    }

    fn next(&mut self) -> Option<Token> {
        let t = self.tokens.get(self.pos).cloned();
        self.pos += t.is_some() as usize;
        t
    }

    fn accept(&mut self, word: &str) -> bool {
        let hit = match self.tokens.get(self.pos) {
            Some(Token::Word(w)) => w.eq_ignore_ascii_case(word),
            Some(Token::Symbol(s)) => s.to_string() == word,
            _ => false,
        };
        if hit {
            self.pos += 1;
        }
        hit
    }

    fn expect(&mut self, word: &str) -> Result<(), DbError> {
        if self.accept(word) { Ok(()) } else { self.fail(format!("expected {word}")) }
    }

    fn name(&mut self) -> Result<String, DbError> {
        match self.next() {
            Some(Token::Word(w)) => Ok(w.to_lowercase()),
            other => {
                self.pos -= usize::from(other.is_some());
                self.fail("expected a name")
            }
        }
    }

    fn value(&mut self) -> Result<Value, DbError> {
        Ok(match self.next() {
            Some(Token::Number(n)) => n.into(),
            Some(Token::Text(s)) => Value::from(s.as_str()),
            Some(Token::Word(w)) => match w.to_uppercase().as_str() {
                "TRUE" => Value::Bool(true),
                "FALSE" => Value::Bool(false),
                "NULL" => Value::Null,
                _ => return self.fail(format!("unexpected word {w}")),
            },
            _ => return self.fail("expected a value"),
        })
    }

    fn list<T>(&mut self, mut item: impl FnMut(&mut Self) -> Result<T, DbError>) -> Result<Vec<T>, DbError> {
        let mut out = vec![item(self)?];
        while self.accept(",") {
            out.push(item(self)?);
        }
        Ok(out)
    }

    fn condition(&mut self) -> Result<Condition, DbError> {
        let mut left = self.conjunction()?;
        while self.accept("or") {
            left = Condition::Or(Box::new(left), Box::new(self.conjunction()?));
        }
        Ok(left)
    }

    fn conjunction(&mut self) -> Result<Condition, DbError> {
        let mut left = self.comparison()?;
        while self.accept("and") {
            let right = self.comparison()?;
            left = Condition::And(Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn comparison(&mut self) -> Result<Condition, DbError> {
        if self.accept("(") {
            let inner = self.condition()?;
            self.expect(")")?;
            return Ok(inner);
        }
        let column = self.name()?;
        let op = match self.next() {
            Some(Token::Symbol('=')) => Op::Eq,
            Some(Token::Symbol('!')) => Op::Ne,
            Some(Token::Symbol('<')) => Op::Lt,
            Some(Token::Symbol('>')) => Op::Gt,
            _ => return self.fail("expected a comparison"),
        };
        Ok(Condition::Compare { column, op, value: self.value()? })
    }

    fn filter(&mut self) -> Result<Option<Condition>, DbError> {
        self.accept("where").then(|| self.condition()).transpose()
    }
}

impl Statement {
    pub fn parse(src: &str) -> Result<Statement, DbError> {
        let tokens = lex(src).map_err(|(at, c)| DbError::Syntax { at, message: format!("stray {c:?}") })?;
        let mut p = Parser { tokens, pos: 0 };
        let first = p.name()?;
        let statement = match &first[..] {
            "create" => {
                let table = p.name()?;
                p.expect("(")?;
                let columns = p.list(|p| {
                    let name = p.name()?;
                    let kind = match p.name()?.as_str() {
                        "int" => Type::Int,
                        "text" => Type::Text,
                        "bool" => Type::Bool,
                        other => return p.fail(format!("unknown type {other}")),
                    };
                    Ok(Column { name, kind })
                })?;
                p.expect(")")?;
                Statement::Create { table, columns }
            }
            "insert" => {
                let table = p.name()?;
                let rows = p.list(|p| {
                    p.expect("(")?;
                    let row = p.list(Parser::value)?;
                    p.expect(")")?;
                    Ok(row)
                })?;
                Statement::Insert { table, rows }
            }
            "select" => {
                let columns = if p.accept("*") { None } else { Some(p.list(|p| p.name())?) };
                p.expect("from")?;
                let table = p.name()?;
                let filter = p.filter()?;
                let order = if p.accept("order") {
                    let column = p.name()?;
                    Some((column, p.accept("desc")))
                } else {
                    None
                };
                let limit = if p.accept("limit") {
                    match p.value()? {
                        Value::Int(n) if n >= 0 => Some(n as usize),
                        v => return p.fail(format!("bad limit {v}")),
                    }
                } else {
                    None
                };
                Statement::Select { table, columns, filter, order, limit }
            }
            "update" => {
                let table = p.name()?;
                p.expect("set")?;
                let sets = p.list(|p| {
                    let column = p.name()?;
                    p.expect("=")?;
                    Ok((column, p.value()?))
                })?;
                Statement::Update { table, sets, filter: p.filter()? }
            }
            "delete" => Statement::Delete { table: p.name()?, filter: p.filter()? },
            "drop" => Statement::Drop(p.name()?),
            other => return Err(DbError::Syntax { at: 1, message: format!("unknown statement {other}") }),
        };
        if p.pos < p.tokens.len() {
            return p.fail("unexpected trailing input");
        }
        Ok(statement)
    }
}
