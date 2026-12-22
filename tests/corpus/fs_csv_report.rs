use std::fs::File;
use std::io::{self, BufRead, BufReader, BufWriter, Write};

#[derive(Debug)]
struct Sale {
    region: String,
    units: u32,
    price: f64,
}

fn write_csv(path: &str) -> io::Result<()> {
    let file = File::create(path)?;
    let mut out = BufWriter::new(file);
    writeln!(out, "region,units,price")?;
    let rows = [("north", 12, 2.5), ("south", 3, 10.0), ("north", 5, 4.25), ("east", 0, 9.99)];
    for (r, u, p) in rows {
        writeln!(out, "{r},{u},{p}")?;
    }
    writeln!(out, "west,x,1.0")?;
    out.flush()
}

fn read_csv(path: &str) -> io::Result<(Vec<Sale>, Vec<String>)> {
    let reader = BufReader::new(File::open(path)?);
    let mut sales = Vec::new();
    let mut bad = Vec::new();
    for (i, line) in reader.lines().enumerate().skip(1) {
        let line = line?;
        let parts: Vec<&str> = line.split(',').collect();
        match (parts[1].parse::<u32>(), parts[2].parse::<f64>()) {
            (Ok(units), Ok(price)) => sales.push(Sale { region: parts[0].to_string(), units, price }),
            _ => bad.push(format!("line {}: {}", i + 1, line)),
        }
    }
    Ok((sales, bad))
}

fn main() -> io::Result<()> {
    let path = std::env::temp_dir().join("r2j_corpus_sales.csv");
    let path = path.to_str().unwrap();
    write_csv(path)?;
    let (sales, bad) = read_csv(path)?;
    let mut regions: Vec<&str> = sales.iter().map(|s| s.region.as_str()).collect();
    regions.sort();
    regions.dedup();
    for r in &regions {
        let total: f64 = sales
            .iter()
            .filter(|s| s.region == *r)
            .map(|s| s.units as f64 * s.price)
            .sum();
        println!("{:<6}{:>8.2}", r, total);
    }
    println!("rows={} bad={:?}", sales.len(), bad);
    println!("first={:?}", sales.first().map(|s| &s.region));
    std::fs::remove_file(path)?;
    match read_csv(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => println!("gone"),
        other => println!("still there: {}", other.is_ok()),
    }
    Ok(())
}
