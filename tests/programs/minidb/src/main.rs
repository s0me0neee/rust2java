mod error;
mod query;
mod table;
mod value;

use error::DbError;
use query::{executor::Outcome, Statement};
use std::io::BufRead;
use table::Database;

fn run(db: &mut Database, line: &str) -> Result<Outcome, DbError> {
    let statement = Statement::parse(line)?;
    query::executor::execute(db, statement)
}

fn main() {
    let mut db = Database::default();
    let mut errors = 0;
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        let line = line.trim();
        if line.is_empty() || line.starts_with("--") {
            continue;
        }
        println!("> {line}");
        match run(&mut db, line) {
            Ok(Outcome::Rows { header, rows }) => print!("{}", table::render(&header, &rows)),
            Ok(Outcome::Changed(n)) => println!("{n} row{}", if n == 1 { "" } else { "s" }),
            Ok(Outcome::Done) => println!("ok"),
            Err(e) => {
                errors += 1;
                println!("error: {e}");
            }
        }
    }
    for name in db.table_names() {
        println!("{name}: {} rows", db.table(name).map_or(0, |t| t.len()));
    }
    println!("{errors} errors");
}
