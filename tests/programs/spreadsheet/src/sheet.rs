use crate::cell::CellRef;
use crate::formula::{self, Formula};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum Content {
    Text(String),
    Number(f64),
    Formula(Formula),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Empty,
    Number(f64),
    Text(String),
    Error(&'static str),
}

#[derive(Debug, PartialEq)]
pub enum SheetError {
    BadRef(String),
    Syntax { at: usize, message: String },
}

impl fmt::Display for SheetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SheetError::BadRef(s) => write!(f, "bad reference {s}"),
            SheetError::Syntax { at, message } => write!(f, "{message} at {at}"),
        }
    }
}

impl std::error::Error for SheetError {}

#[derive(Default)]
pub struct Sheet {
    cells: BTreeMap<CellRef, Content>,
    cache: RefCell<HashMap<CellRef, Option<Value>>>,
}

impl Sheet {
    pub fn set(&mut self, at: CellRef, text: &str) -> Result<(), SheetError> {
        let content = if let Some(body) = text.strip_prefix('=') {
            Content::Formula(formula::parse(body)?)
        } else {
            text.parse().map(Content::Number).unwrap_or_else(|_| Content::Text(text.to_string()))
        };
        self.cells.insert(at, content);
        self.cache.get_mut().clear();
        Ok(())
    }

    pub fn value(&self, at: CellRef) -> Value {
        // An entry of `None` marks a cell that is still being computed.
        if let Some(hit) = self.cache.borrow().get(&at) {
            return hit.clone().unwrap_or(Value::Error("#CYCLE"));
        }
        self.cache.borrow_mut().insert(at, None);
        let value = match self.cells.get(&at) {
            None => Value::Empty,
            Some(Content::Text(s)) => Value::Text(s.clone()),
            Some(Content::Number(n)) => Value::Number(*n),
            Some(Content::Formula(f)) => self.eval(f).map_or_else(Value::Error, Value::Number),
        };
        self.cache.borrow_mut().insert(at, Some(value.clone()));
        value
    }

    fn eval(&self, f: &Formula) -> Result<f64, &'static str> {
        match f {
            Formula::Number(n) => Ok(*n),
            Formula::Cell(r) => match self.value(*r) {
                Value::Number(n) => Ok(n),
                Value::Empty => Ok(0.0),
                Value::Text(_) => Err("#TYPE"),
                Value::Error(e) => Err(e),
            },
            Formula::Neg(inner) => self.eval(inner).map(|n| -n),
            Formula::Op(a, op, b) => {
                let (a, b) = (self.eval(a)?, self.eval(b)?);
                match op {
                    '+' => Ok(a + b),
                    '-' => Ok(a - b),
                    '*' => Ok(a * b),
                    '/' if b == 0.0 => Err("#DIV/0"),
                    '/' => Ok(a / b),
                    _ => unreachable!("operator {op}"),
                }
            }
            Formula::Call(func, area) => {
                let mut numbers = Vec::new();
                for r in area.cells() {
                    match self.value(r) {
                        Value::Number(n) => numbers.push(n),
                        Value::Error(e) => return Err(e),
                        Value::Empty | Value::Text(_) => (),
                    }
                }
                func.apply(&numbers).ok_or("#EMPTY")
            }
        }
    }

    pub fn precedents(&self, at: CellRef) -> BTreeSet<CellRef> {
        fn collect(f: &Formula, into: &mut BTreeSet<CellRef>) {
            match f {
                Formula::Number(_) => {}
                Formula::Cell(r) => {
                    into.insert(*r);
                }
                Formula::Neg(x) => collect(x, into),
                Formula::Op(a, _, b) => {
                    collect(a, into);
                    collect(b, into);
                }
                Formula::Call(_, area) => into.extend(area.cells()),
            }
        }
        let mut direct = BTreeSet::new();
        if let Some(Content::Formula(f)) = self.cells.get(&at) {
            collect(f, &mut direct);
        }
        let mut all = direct.clone();
        for r in direct {
            all.append(&mut self.precedents(r));
        }
        all
    }
}

impl fmt::Display for Sheet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let max_col = self.cells.keys().map(|r| r.col).max().unwrap_or(0);
        let max_row = self.cells.keys().map(|r| r.row).max().unwrap_or(0);
        write!(f, "{:>3}", "")?;
        for col in 0..=max_col {
            write!(f, " {:^9}", CellRef::column_name(col))?;
        }
        for row in 0..=max_row {
            write!(f, "\n{:>3}", row + 1)?;
            for col in 0..=max_col {
                match self.value(CellRef::new(col, row)) {
                    Value::Empty => write!(f, " {:>9}", "")?,
                    Value::Number(n) => write!(f, " {n:>9.2}")?,
                    Value::Text(t) => write!(f, " {t:<9}")?,
                    Value::Error(e) => write!(f, " {e:^9}")?,
                }
            }
        }
        Ok(())
    }
}
