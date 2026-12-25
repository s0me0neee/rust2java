use std::io::{self, BufWriter, Write};

fn table<W: Write>(out: &mut W, rows: &[(&str, i32)]) -> io::Result<()> {
    for (name, n) in rows {
        writeln!(out, "{name:<6}{n:>4}")?;
    }
    rule(out, 10)
}

fn rule(out: &mut impl Write, n: usize) -> io::Result<()> {
    write!(out, "{}", "-".repeat(n))?;
    writeln!(out)
}

fn total(out: &mut dyn Write, rows: &[(&str, i32)]) {
    writeln!(out, "total {}", rows.iter().map(|r| r.1).sum::<i32>()).unwrap();
    out.flush().unwrap();
}

struct Report<W> {
    out: W,
    lines: usize,
}

impl<W: Write> Report<W> {
    fn new(out: W) -> Self {
        Report { out, lines: 0 }
    }
    fn line(&mut self, text: &str) -> io::Result<&mut Self> {
        self.lines += 1;
        writeln!(self.out, "{}: {text}", self.lines)?;
        Ok(self)
    }
}

struct Log {
    sink: Box<dyn Write>,
}

fn main() -> io::Result<()> {
    let rows = [("ab", 1), ("cde", 20)];
    let stdout = io::stdout();
    let mut out = BufWriter::new(stdout.lock());
    table(&mut out, &rows)?;
    total(&mut out, &rows);
    rule(&mut out, 3)?;
    let mut report = Report::new(out);
    report.line("one")?.line("two")?;
    report.out.flush()?;
    drop(report);
    let mut log = Log { sink: Box::new(io::stdout()) };
    writeln!(log.sink, "logged {}", 5)?;
    table(&mut io::stdout(), &rows[..1])
}
