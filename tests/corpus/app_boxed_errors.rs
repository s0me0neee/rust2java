use std::error::Error;
use std::fmt;
use std::num::ParseIntError;

#[derive(Debug)]
enum ConfigError {
    Missing(String),
    Range { key: String, value: i64, max: i64 },
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            ConfigError::Missing(k) => write!(f, "missing key `{}`", k),
            ConfigError::Range { key, value, max } => write!(f, "{} = {} exceeds {}", key, value, max),
        }
    }
}

impl Error for ConfigError {}

fn lookup<'a>(pairs: &[(&'a str, &'a str)], key: &str) -> Result<&'a str, ConfigError> {
    pairs
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, v)| *v)
        .ok_or_else(|| ConfigError::Missing(key.to_string()))
}

fn number(pairs: &[(&str, &str)], key: &str, max: i64) -> Result<i64, Box<dyn Error>> {
    let raw = lookup(pairs, key)?;
    let value: i64 = raw.trim().parse()?;
    if value > max {
        return Err(Box::new(ConfigError::Range { key: key.to_string(), value, max }));
    }
    Ok(value)
}

fn sum_list(s: &str) -> Result<i64, ParseIntError> {
    s.split(',').map(|p| p.trim().parse::<i64>()).sum()
}

fn load(text: &str) -> Result<(i64, i64, i64), Box<dyn Error>> {
    let pairs: Vec<(&str, &str)> = text.lines().filter_map(|l| l.split_once('=')).map(|(k, v)| (k.trim(), v.trim())).collect();
    let port = number(&pairs, "port", 65535)?;
    let workers = number(&pairs, "workers", 64)?;
    let weights = sum_list(lookup(&pairs, "weights")?)?;
    Ok((port, workers, weights))
}

fn main() -> Result<(), Box<dyn Error>> {
    let configs = [
        "port = 8080\nworkers = 8\nweights = 1, 2, 3",
        "port = 8080\nweights = 1",
        "port = 99999\nworkers = 2\nweights = 1",
        "port = 80\nworkers = many\nweights = 1",
        "port = 80\nworkers = 4\nweights = 1, x",
    ];
    for (i, c) in configs.iter().enumerate() {
        match load(c) {
            Ok((p, w, s)) => println!("#{} ok port={} workers={} weights={}", i, p, w, s),
            Err(e) => println!("#{} error: {}", i, e),
        }
    }
    let total = sum_list("10, 20, 30")?;
    println!("total {}", total);
    Ok(())
}
