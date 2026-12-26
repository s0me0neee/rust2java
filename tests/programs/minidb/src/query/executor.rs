use super::{Condition, Op, Statement};
use crate::error::DbError;
use crate::table::{Database, Row, Table};
use crate::value::Value;
use std::cmp::Ordering;

pub enum Outcome {
    Rows { header: Vec<String>, rows: Vec<Row> },
    Changed(usize),
    Done,
}

type Predicate = Box<dyn Fn(&Row) -> bool>;

fn compile(table: &Table, condition: &Condition) -> Result<Predicate, DbError> {
    Ok(match condition {
        Condition::Compare { column, op, value } => {
            let index = table.column(column)?;
            let (op, value) = (*op, value.clone());
            Box::new(move |row| match (op, row[index].compare(&value)) {
                (Op::Eq, None) => row[index] == Value::Null && value == Value::Null,
                (Op::Ne, None) => row[index] != value,
                (Op::Eq, Some(o)) => o == Ordering::Equal,
                (Op::Ne, Some(o)) => o != Ordering::Equal,
                (Op::Lt, o) => o == Some(Ordering::Less),
                (Op::Gt, o) => o == Some(Ordering::Greater),
            })
        }
        Condition::And(a, b) => {
            let (a, b) = (compile(table, a)?, compile(table, b)?);
            Box::new(move |r| a(r) && b(r))
        }
        Condition::Or(a, b) => {
            let (a, b) = (compile(table, a)?, compile(table, b)?);
            Box::new(move |r| a(r) || b(r))
        }
    })
}

fn predicate(table: &Table, filter: Option<&Condition>) -> Result<Predicate, DbError> {
    match filter {
        Some(c) => compile(table, c),
        None => Ok(Box::new(|_| true)),
    }
}

pub fn execute(db: &mut Database, statement: Statement) -> Result<Outcome, DbError> {
    match statement {
        Statement::Create { table, columns } => {
            db.create(Table::new(&table, columns))?;
            Ok(Outcome::Done)
        }
        Statement::Insert { table, rows } => {
            let target = db.require_mut(&table)?;
            let n = rows.len();
            for row in rows {
                target.insert(row)?;
            }
            Ok(Outcome::Changed(n))
        }
        Statement::Select { table, columns, filter, order, limit } => {
            let t = db.require(&table)?;
            let keep = predicate(t, filter.as_ref())?;
            let mut found: Vec<&Row> = t.iter().filter(|r| keep(r)).collect();
            if let Some((column, descending)) = order {
                let i = t.column(&column)?;
                found.sort_by(|a, b| {
                    let o = a[i].compare(&b[i]).unwrap_or_else(|| (a[i] != Value::Null).cmp(&(b[i] != Value::Null)));
                    if descending { o.reverse() } else { o }
                });
            }
            found.truncate(limit.unwrap_or(usize::MAX));
            let header = columns.unwrap_or_else(|| t.columns.iter().map(|c| c.name.clone()).collect());
            let picks = header.iter().map(|c| t.column(c)).collect::<Result<Vec<_>, _>>()?;
            let rows = found.iter().map(|r| picks.iter().map(|&i| r[i].clone()).collect()).collect();
            Ok(Outcome::Rows { header, rows })
        }
        Statement::Update { table, sets, filter } => {
            let t = db.require_mut(&table)?;
            let keep = predicate(t, filter.as_ref())?;
            let mut changes = Vec::new();
            for (column, value) in sets {
                let i = t.column(&column)?;
                let expected = t.columns[i].kind;
                if !value.fits(expected) {
                    return Err(DbError::TypeMismatch { column, expected, got: value.kind() });
                }
                changes.push((i, value));
            }
            let n = t.update(|row| {
                let hit = keep(row);
                if hit {
                    for (i, v) in &changes {
                        row[*i] = v.clone();
                    }
                }
                hit
            });
            Ok(Outcome::Changed(n))
        }
        Statement::Delete { table, filter } => {
            let t = db.require_mut(&table)?;
            let doomed = predicate(t, filter.as_ref())?;
            Ok(Outcome::Changed(t.delete(doomed)))
        }
        Statement::Drop(name) => {
            let gone = db.drop_table(&name)?;
            Ok(Outcome::Changed(gone.len()))
        }
    }
}
