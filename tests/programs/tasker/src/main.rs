mod cli;
mod model;
mod store;

use cli::Command;
use std::io::{self, BufRead, Write};
use store::{memory::MemoryStore, Store, StoreError};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let stdin = io::stdin();
    let mut out = io::BufWriter::new(io::stdout().lock());
    let mut store = MemoryStore::new();
    let mut failures = 0;
    for line in stdin.lock().lines() {
        let line = line?;
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        writeln!(out, "> {line}")?;
        let command: Command = match line.parse() {
            Ok(c) => c,
            Err(e) => {
                failures += 1;
                writeln!(out, "  ? {e}")?;
                continue;
            }
        };
        if matches!(command, Command::Quit) {
            break;
        }
        if let Err(e) = execute(command, &mut store, &mut out) {
            failures += 1;
            writeln!(out, "  ! {e}")?;
        }
    }
    writeln!(out, "{} task(s), {failures} failure(s)", store.len())?;
    out.flush()?;
    if failures > 3 {
        std::process::exit(3);
    }
    Ok(())
}

fn execute<S: Store, W: Write>(command: Command, store: &mut S, out: &mut W) -> Result<(), StoreError> {
    match command {
        Command::Add { title, priority, tags } => {
            let id = store.add(title, priority, tags)?;
            writeln!(out, "  added #{id}")?;
        }
        Command::Done(id) => {
            let task = store.get_mut(id)?;
            let was = task.complete();
            writeln!(out, "  {}", if was { "done" } else { "already done" })?;
        }
        Command::Depends { task, on } => store.link(task, on)?,
        Command::Tag(id, tag) => {
            store.get_mut(id)?.tags.insert(tag);
        }
        Command::List(filter) => {
            let mut tasks: Vec<_> = store.iter().filter(|t| filter.matches(t)).collect();
            tasks.sort_by(|a, b| b.priority.cmp(&a.priority).then(a.id.cmp(&b.id)));
            for t in tasks {
                writeln!(out, "  {t}")?;
            }
        }
        Command::Plan => {
            let order = store.plan()?;
            let names: Vec<String> = order.iter().map(|id| id.to_string()).collect();
            writeln!(out, "  plan: {}", names.join(", "))?;
        }
        Command::Quit => unreachable!(),
    }
    Ok(())
}
