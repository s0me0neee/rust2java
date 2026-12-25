use std::collections::BTreeMap;
use std::fmt;
use std::str::FromStr;

#[derive(Debug, Clone, PartialEq)]
enum Value {
    Bool(bool),
    Int(i64),
    Float(f64),
    Text(String),
    List(Vec<Value>),
}

#[derive(Debug, PartialEq, Eq)]
enum ParseError {
    MissingBracket { line: usize },
    MissingEquals { line: usize, text: String },
    EmptyKey(usize),
    DuplicateKey(usize, String),
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ParseError::MissingBracket { line } => write!(f, "line {line}: section header is not closed"),
            ParseError::MissingEquals { line, text } => write!(f, "line {}: expected key = value, got {:?}", line, text),
            ParseError::EmptyKey(line) => write!(f, "line {line}: empty key"),
            ParseError::DuplicateKey(line, key) => write!(f, "line {line}: `{key}` is already set"),
        }
    }
}

impl std::error::Error for ParseError {}

impl From<&str> for Value {
    fn from(raw: &str) -> Self {
        let raw = raw.trim();
        if let Some(inner) = raw.strip_prefix('[').and_then(|r| r.strip_suffix(']')) {
            return Value::List(inner.split(',').filter(|s| !s.trim().is_empty()).map(Value::from).collect());
        }
        match raw {
            "true" | "yes" | "on" => return Value::Bool(true),
            "false" | "no" | "off" => return Value::Bool(false),
            _ => {}
        }
        if let Ok(n) = raw.parse::<i64>() {
            Value::Int(n)
        } else if let Ok(x) = raw.parse::<f64>() {
            Value::Float(x)
        } else {
            Value::Text(raw.trim_matches('"').to_owned())
        }
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Value::Bool(b) => write!(f, "{b}"),
            Value::Int(n) => write!(f, "{n}"),
            Value::Float(x) => write!(f, "{x:.3}"),
            Value::Text(s) => f.write_str(s),
            Value::List(items) => {
                f.write_str("[")?;
                for (i, item) in items.iter().enumerate() {
                    if i > 0 {
                        f.write_str(", ")?;
                    }
                    write!(f, "{item}")?;
                }
                f.write_str("]")
            }
        }
    }
}

#[derive(Debug, Default)]
struct Config {
    sections: BTreeMap<String, BTreeMap<String, Value>>,
}

impl FromStr for Config {
    type Err = ParseError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let mut config = Config::default();
        let mut current = String::from("global");
        for (idx, line) in text.lines().enumerate() {
            let line_no = idx + 1;
            let line = match line.find(|c| c == '#' || c == ';') {
                Some(pos) => &line[..pos],
                None => line,
            }
            .trim();
            if line.is_empty() {
                continue;
            }
            if let Some(rest) = line.strip_prefix('[') {
                let name = rest.strip_suffix(']').ok_or(ParseError::MissingBracket { line: line_no })?;
                current = name.trim().to_lowercase();
                config.sections.entry(current.clone()).or_default();
                continue;
            }
            let (key, value) = line
                .split_once('=')
                .ok_or_else(|| ParseError::MissingEquals { line: line_no, text: line.to_string() })?;
            let key = key.trim();
            if key.is_empty() {
                return Err(ParseError::EmptyKey(line_no));
            }
            let section = config.sections.entry(current.clone()).or_default();
            if section.insert(key.to_string(), Value::from(value)).is_some() {
                return Err(ParseError::DuplicateKey(line_no, key.to_string()));
            }
        }
        Ok(config)
    }
}

impl Config {
    fn get(&self, path: &str) -> Option<&Value> {
        let (section, key) = path.split_once('.').unwrap_or(("global", path));
        self.sections.get(section)?.get(key)
    }

    fn int(&self, path: &str, default: i64) -> i64 {
        match self.get(path) {
            Some(Value::Int(n)) => *n,
            Some(Value::Float(x)) => *x as i64,
            _ => default,
        }
    }

    fn merge(&mut self, other: Config) {
        for (name, values) in other.sections {
            self.sections.entry(name).or_default().extend(values);
        }
    }
}

const BASE: &str = r#"
name = demo   # trailing comment
debug = off
[Server]
host = "localhost"
port = 8080
ratio = 0.75
tags = [web, 2, yes, ]

[paths]
root = /var/lib
"#;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut config: Config = BASE.parse()?;
    config.merge("debug = on\n[server]\nport = 9090\ntimeout = 2.9".parse()?);
    for (section, values) in &config.sections {
        println!("[{section}]");
        for (k, v) in values {
            println!("  {k:<8}= {v}");
        }
    }
    println!("{:?}", config.get("server.tags"));
    println!("{:?}", config.get("server.nope").is_none());
    println!("port {} timeout {} retries {}", config.int("server.port", 1), config.int("server.timeout", 1), config.int("server.retries", 3));

    for bad in ["[oops\nx=1", "a=1\njust text", " = 5", "a=1\nb=2\na=3"] {
        match bad.parse::<Config>() {
            Ok(c) => println!("unexpected {c:?}"),
            Err(e) => println!("{e} / {e:?}"),
        }
    }
    Ok(())
}
