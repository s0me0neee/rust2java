use std::collections::BTreeMap;
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
enum CsvError {
    UnterminatedQuote { line: usize },
    ColumnCount { line: usize, expected: usize, found: usize },
    MissingColumn(String),
}

impl fmt::Display for CsvError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CsvError::UnterminatedQuote { line } => write!(f, "line {line}: unterminated quote"),
            CsvError::ColumnCount { line, expected, found } => {
                write!(f, "line {line}: expected {expected} columns, found {found}")
            }
            CsvError::MissingColumn(name) => write!(f, "no column named {name:?}"),
        }
    }
}

impl std::error::Error for CsvError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ColumnType {
    Integer,
    Float,
    Text,
}

#[derive(Debug, Default, Clone)]
struct Summary {
    count: usize,
    sum: f64,
    min: Option<f64>,
    max: Option<f64>,
}

impl Summary {
    fn add(&mut self, v: f64) {
        self.count += 1;
        self.sum += v;
        self.min = Some(self.min.map_or(v, |m| m.min(v)));
        self.max = Some(match self.max {
            Some(m) if m > v => m,
            _ => v,
        });
    }

    fn mean(&self) -> Option<f64> {
        (self.count > 0).then(|| self.sum / self.count as f64)
    }
}

struct Table {
    header: Vec<String>,
    rows: Vec<Vec<String>>,
}

fn split_line(line: &str, number: usize) -> Result<Vec<String>, CsvError> {
    let mut fields = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match (c, quoted) {
            ('"', true) if chars.peek() == Some(&'"') => {
                current.push('"');
                chars.next();
            }
            ('"', _) => quoted = !quoted,
            (',', false) => fields.push(std::mem::take(&mut current)),
            (c, _) => current.push(c),
        }
    }
    if quoted {
        return Err(CsvError::UnterminatedQuote { line: number });
    }
    fields.push(current);
    Ok(fields)
}

impl Table {
    fn parse(text: &str) -> Result<Self, CsvError> {
        let mut lines = text.lines().enumerate().filter(|(_, l)| !l.trim().is_empty());
        let header = match lines.next() {
            Some((i, l)) => split_line(l, i + 1)?,
            None => vec![],
        };
        let rows = lines
            .map(|(i, l)| {
                let row = split_line(l, i + 1)?;
                if row.len() != header.len() {
                    return Err(CsvError::ColumnCount { line: i + 1, expected: header.len(), found: row.len() });
                }
                Ok(row)
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Table { header, rows })
    }

    fn index_of(&self, name: &str) -> Result<usize, CsvError> {
        self.header
            .iter()
            .position(|h| h == name)
            .ok_or_else(|| CsvError::MissingColumn(name.to_owned()))
    }

    fn column_type(&self, index: usize) -> ColumnType {
        let cells = self.rows.iter().map(|r| r[index].as_str()).filter(|c| !c.is_empty());
        let mut kind = ColumnType::Integer;
        for cell in cells {
            if cell.parse::<i64>().is_ok() {
                continue;
            }
            kind = if cell.parse::<f64>().is_ok() { ColumnType::Float } else { return ColumnType::Text };
        }
        kind
    }

    fn group_by(&self, key: &str, value: &str) -> Result<BTreeMap<&str, Summary>, CsvError> {
        let (k, v) = (self.index_of(key)?, self.index_of(value)?);
        let mut groups: BTreeMap<&str, Summary> = BTreeMap::new();
        for row in &self.rows {
            if let Ok(number) = row[v].parse::<f64>() {
                groups.entry(&row[k]).or_default().add(number);
            }
        }
        Ok(groups)
    }
}

const DATA: &str = "\
name,team,score,note
Ann,red,12,\"fast, careful\"
Bob,blue,7.5,
Cid,red,9,\"says \"\"hi\"\"\"
Dee,blue,,absent
Eve,green,15,ok
";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let table = Table::parse(DATA)?;
    for (i, name) in table.header.iter().enumerate() {
        println!("{name:<6} {:?}", table.column_type(i));
    }
    for row in table.rows.iter().filter(|r| !r[3].is_empty()) {
        println!("{:>4}: {}", row[0], row[3]);
    }
    for (team, s) in table.group_by("team", "score")? {
        let mean = s.mean().map(|m| format!("{m:.2}")).unwrap_or_else(|| "-".into());
        println!("{team:<6}|{:>3}|{:>6}|{:?}..{:?}", s.count, mean, s.min, s.max);
    }
    for bad in ["a,b\n1,2,3\n", "a\n\"open\n"] {
        match Table::parse(bad) {
            Ok(t) => println!("parsed {} rows", t.rows.len()),
            Err(e) => println!("error: {e}"),
        }
    }
    if let Err(e) = table.group_by("team", "points") {
        println!("{e} / {e:?}");
    }
    Ok(())
}
