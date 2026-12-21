use std::fmt;
use std::num::ParseIntError;

#[derive(Debug)]
enum ConfigError {
    MissingKey(String),
    BadNumber { key: String, source: ParseIntError },
    OutOfRange(String, i64),
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConfigError::MissingKey(k) => write!(f, "missing key '{k}'"),
            ConfigError::BadNumber { key, source } => write!(f, "bad number for {key}: {source}"),
            ConfigError::OutOfRange(k, v) => write!(f, "{k}={v} out of range"),
        }
    }
}

#[derive(Debug)]
struct Config {
    port: u16,
    workers: u8,
    name: String,
}

fn lookup<'a>(pairs: &'a [(String, String)], key: &str) -> Result<&'a str, ConfigError> {
    pairs
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.as_str())
        .ok_or_else(|| ConfigError::MissingKey(key.to_string()))
}

fn number(pairs: &[(String, String)], key: &str, lo: i64, hi: i64) -> Result<i64, ConfigError> {
    let raw = lookup(pairs, key)?;
    let v: i64 = raw
        .parse()
        .map_err(|e| ConfigError::BadNumber { key: key.to_string(), source: e })?;
    if v < lo || v > hi {
        return Err(ConfigError::OutOfRange(key.to_string(), v));
    }
    Ok(v)
}

fn parse_config(text: &str) -> Result<Config, ConfigError> {
    let pairs: Vec<(String, String)> = text
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .filter_map(|l| l.split_once('='))
        .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
        .collect();
    Ok(Config {
        port: number(&pairs, "port", 1, 65535)? as u16,
        workers: number(&pairs, "workers", 1, 64)? as u8,
        name: lookup(&pairs, "name").unwrap_or("default").to_string(),
    })
}

fn main() {
    let inputs = [
        "port = 8080\nworkers=4\nname = api",
        "# comment\nport=80\nworkers=8",
        "port=99999\nworkers=2",
        "port=http\nworkers=2",
        "workers=2",
    ];
    for text in inputs {
        match parse_config(text) {
            Ok(c) => println!("ok {} {} {}", c.port, c.workers, c.name),
            Err(e) => println!("error: {e}"),
        }
    }

    let good: Result<Vec<i32>, _> = "1 2 3".split(' ').map(str::parse::<i32>).collect();
    let bad: Result<Vec<i32>, _> = "1 two 3".split(' ').map(str::parse::<i32>).collect();
    println!("{:?}", good);
    println!("{}", bad.unwrap_err());
    let (oks, errs): (Vec<_>, Vec<_>) = ["4", "-", "16", ""].iter().map(|s| s.parse::<u8>()).partition(|r| r.is_ok());
    let oks: Vec<u8> = oks.into_iter().map(Result::unwrap).collect();
    println!("{:?} {}", oks, errs.len());
    let sum: Result<i32, String> = [Ok(1), Err("first".to_string()), Err("second".to_string())].into_iter().sum();
    println!("{:?}", sum);

    let r: Result<i32, String> = Ok(10);
    let e: Result<i32, String> = Err("boom".into());
    println!("{:?} {:?}", r.as_ref().map(|x| x * 2), e.as_ref().map_err(|s| s.len()));
    println!("{} {}", r.clone().unwrap_or(0), e.clone().unwrap_or_else(|s| s.len() as i32));
    println!("{:?} {:?}", r.clone().ok(), e.clone().err());
    println!("{:?}", r.clone().and_then(|x| if x > 5 { Err(format!("{x} too big")) } else { Ok(x) }));
    println!("{:?}", e.clone().or_else(|_| Ok::<i32, String>(0)));
    println!("{} {}", r.clone().is_ok_and(|x| x == 10), e.clone().is_err_and(|s| s.is_empty()));
    println!("{}", e.iter().count() + r.iter().count());
    let exit = match parse_config("port=0\nworkers=1") {
        Ok(_) => 0,
        Err(ConfigError::OutOfRange(k, _)) => {
            println!("range error on {k}");
            3
        }
        Err(_) => 1,
    };
    std::process::exit(exit);
}
