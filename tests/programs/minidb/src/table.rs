use crate::error::DbError;
use crate::value::{Type, Value};
use std::collections::BTreeMap;

pub type Row = Vec<Value>;

#[derive(Debug, Clone)]
pub struct Column {
    pub name: String,
    pub kind: Type,
}

#[derive(Debug)]
pub struct Table {
    name: String,
    pub columns: Vec<Column>,
    rows: Vec<Row>,
}

impl Table {
    pub fn new(name: &str, columns: Vec<Column>) -> Self {
        Table { name: name.to_string(), columns, rows: Vec::new() }
    }

    pub fn len(&self) -> usize {
        self.rows.len()
    }

    pub fn column(&self, name: &str) -> Result<usize, DbError> {
        self.columns.iter().position(|c| c.name == name).ok_or_else(|| DbError::NoColumn {
            table: self.name.clone(),
            column: name.to_string(),
        })
    }

    pub fn insert(&mut self, row: Row) -> Result<(), DbError> {
        if row.len() != self.columns.len() {
            return Err(DbError::Arity { expected: self.columns.len(), got: row.len() });
        }
        for (value, column) in row.iter().zip(&self.columns) {
            if !value.fits(column.kind) {
                return Err(DbError::TypeMismatch { column: column.name.clone(), expected: column.kind, got: value.kind() });
            }
        }
        self.rows.push(row);
        Ok(())
    }

    pub fn iter(&self) -> impl Iterator<Item = &Row> {
        self.rows.iter()
    }

    pub fn update<F>(&mut self, mut change: F) -> usize
    where
        F: FnMut(&mut Row) -> bool,
    {
        let mut n = 0;
        for row in self.rows.iter_mut() {
            if change(row) {
                n += 1;
            }
        }
        n
    }

    pub fn delete(&mut self, doomed: impl Fn(&Row) -> bool) -> usize {
        let before = self.rows.len();
        self.rows.retain(|r| !doomed(r));
        before - self.rows.len()
    }
}

#[derive(Default)]
pub struct Database {
    tables: BTreeMap<String, Table>,
}

impl Database {
    pub fn create(&mut self, table: Table) -> Result<(), DbError> {
        if self.tables.contains_key(&table.name) {
            return Err(DbError::Exists(table.name));
        }
        self.tables.insert(table.name.clone(), table);
        Ok(())
    }

    pub fn table(&self, name: &str) -> Option<&Table> {
        self.tables.get(name)
    }

    pub fn require(&self, name: &str) -> Result<&Table, DbError> {
        self.table(name).ok_or_else(|| DbError::NoTable(name.into()))
    }

    pub fn require_mut(&mut self, name: &str) -> Result<&mut Table, DbError> {
        self.tables.get_mut(name).ok_or_else(|| DbError::NoTable(name.into()))
    }

    pub fn drop_table(&mut self, name: &str) -> Result<Table, DbError> {
        self.tables.remove(name).ok_or(DbError::NoTable(name.to_owned()))
    }

    pub fn table_names(&self) -> impl Iterator<Item = &String> + '_ {
        self.tables.keys()
    }
}

pub fn render(header: &[String], rows: &[Row]) -> String {
    let widths: Vec<usize> = header
        .iter()
        .enumerate()
        .map(|(i, h)| rows.iter().map(|r| r[i].to_string().len()).chain([h.len()]).max().unwrap())
        .collect();
    let mut out = String::new();
    let head: Vec<String> = header.iter().zip(&widths).map(|(h, w)| format!("{h:<w$}")).collect();
    out += &format!("{}\n", head.join(" | "));
    out += &format!("{}\n", widths.iter().map(|w| "-".repeat(*w)).collect::<Vec<_>>().join("-+-"));
    for row in rows {
        let cells: Vec<String> = row.iter().zip(&widths).map(|(v, &w)| format!("{v:w$}")).collect();
        out.push_str(cells.join(" | ").trim_end());
        out.push('\n');
    }
    out
}
