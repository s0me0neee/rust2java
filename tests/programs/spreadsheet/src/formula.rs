use crate::cell::{Area, CellRef};
use crate::sheet::SheetError;

#[derive(Debug, Clone, PartialEq)]
pub enum Formula {
    Number(f64),
    Cell(CellRef),
    Neg(Box<Formula>),
    Op(Box<Formula>, char, Box<Formula>),
    Call(Func, Area),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Func {
    Sum,
    Avg,
    Min,
    Max,
    Count,
}

impl Func {
    pub fn apply(self, values: &[f64]) -> Option<f64> {
        let total: f64 = values.iter().sum();
        match self {
            Func::Sum => Some(total),
            Func::Count => Some(values.len() as f64),
            _ if values.is_empty() => None,
            Func::Avg => Some(total / values.len() as f64),
            Func::Min => values.iter().copied().reduce(f64::min),
            Func::Max => values.iter().cloned().fold(None, |m: Option<f64>, v| Some(m.map_or(v, |m| m.max(v)))),
        }
    }
}

pub fn parse(text: &str) -> Result<Formula, SheetError> {
    let mut p = Parser { src: text, at: 0 };
    let f = p.sum()?;
    p.skip_spaces();
    match p.rest().chars().next() {
        None => Ok(f),
        Some(c) => Err(p.error(&format!("unexpected {c:?}"))),
    }
}

struct Parser<'s> {
    src: &'s str,
    at: usize,
}

impl<'s> Parser<'s> {
    fn rest(&self) -> &'s str {
        &self.src[self.at..]
    }

    fn error(&self, message: &str) -> SheetError {
        SheetError::Syntax { at: self.at, message: message.to_string() }
    }

    fn skip_spaces(&mut self) {
        self.at += self.rest().len() - self.rest().trim_start().len();
    }

    fn eat(&mut self, options: &[char]) -> Option<char> {
        self.skip_spaces();
        let c = self.rest().chars().next().filter(|c| options.contains(c))?;
        self.at += c.len_utf8();
        Some(c)
    }

    fn word(&mut self, accept: impl Fn(char) -> bool) -> &'s str {
        self.skip_spaces();
        let rest = self.rest();
        let end = rest.find(|c| !accept(c)).unwrap_or(rest.len());
        self.at += end;
        &rest[..end]
    }

    fn sum(&mut self) -> Result<Formula, SheetError> {
        let mut left = self.product()?;
        while let Some(op) = self.eat(&['+', '-']) {
            left = Formula::Op(Box::new(left), op, Box::new(self.product()?));
        }
        Ok(left)
    }

    fn product(&mut self) -> Result<Formula, SheetError> {
        let mut left = self.atom()?;
        while let Some(op) = self.eat(&['*', '/']) {
            let right = self.atom()?;
            left = Formula::Op(Box::new(left), op, Box::new(right));
        }
        Ok(left)
    }

    fn atom(&mut self) -> Result<Formula, SheetError> {
        if self.eat(&['-']).is_some() {
            return Ok(Formula::Neg(Box::new(self.atom()?)));
        }
        if self.eat(&['(']).is_some() {
            let inner = self.sum()?;
            return self.eat(&[')']).map(|_| inner).ok_or_else(|| self.error("missing )"));
        }
        let word = self.word(|c| c.is_ascii_alphanumeric() || c == '.');
        if word.is_empty() {
            return Err(self.error("expected a value"));
        }
        if word.starts_with(|c: char| c.is_ascii_digit()) {
            return word.parse().map(Formula::Number).map_err(|_| self.error("bad number"));
        }
        if self.eat(&['(']).is_none() {
            return Ok(Formula::Cell(word.parse()?));
        }
        let func = match word {
            "SUM" => Func::Sum,
            "AVG" => Func::Avg,
            "MIN" => Func::Min,
            "MAX" => Func::Max,
            "COUNT" => Func::Count,
            _ => return Err(self.error(&format!("no function {word}"))),
        };
        let from = self.word(|c| c.is_ascii_alphanumeric()).parse()?;
        self.eat(&[':']).ok_or_else(|| self.error("expected :"))?;
        let to = self.word(char::is_alphanumeric).parse()?;
        self.eat(&[')']).ok_or_else(|| self.error("missing )"))?;
        Ok(Formula::Call(func, Area { from, to }))
    }
}
