use std::collections::{BTreeMap, HashMap};
use std::fmt;
#[derive(Debug, Clone, PartialEq)]
enum Value { Int(i64), Text(String), List(Vec<Value>) }
impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Int(n) => write!(f, "{n}"),
            Value::Text(s) => write!(f, "{s:?}"),
            Value::List(vs) => {
                f.write_str("[")?;
                for (i, v) in vs.iter().enumerate() { if i > 0 { f.write_str(", ")?; } write!(f, "{v}")?; }
                f.write_str("]")
            }
        }
    }
}
#[derive(Debug)]
enum CmdError { Unknown(String), Missing(&'static str), Type { key: String, want: &'static str } }
impl fmt::Display for CmdError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unknown(c) => write!(f, "unknown command `{c}`"),
            Self::Missing(what) => write!(f, "missing {what}"),
            Self::Type { key, want } => write!(f, "`{key}` is not {want}"),
        }
    }
}
impl std::error::Error for CmdError {}
type Res<T> = Result<T, CmdError>;
#[derive(Default)]
struct Store { data: BTreeMap<String, Value>, undo: Vec<(String, Option<Value>)>, hits: HashMap<String, u32> }
impl Store {
    fn run(&mut self, line: &str) -> Res<Option<String>> {
        let mut words = line.split_whitespace();
        let cmd = words.next().ok_or(CmdError::Missing("command"))?;
        *self.hits.entry(cmd.to_lowercase()).or_default() += 1;
        match cmd.to_ascii_lowercase().as_str() {
            "set" => {
                let key = words.next().ok_or(CmdError::Missing("key"))?.to_owned();
                let raw = words.collect::<Vec<_>>().join(" ");
                if raw.is_empty() { return Err(CmdError::Missing("value")); }
                let value = raw.parse().map(Value::Int).unwrap_or(Value::Text(raw));
                let old = self.data.insert(key.clone(), value);
                self.undo.push((key, old));
                Ok(None)
            }
            "get" => {
                let key = words.next().ok_or(CmdError::Missing("key"))?;
                Ok(self.data.get(key).map(|v| v.to_string()))
            }
            "incr" => {
                let key = words.next().ok_or(CmdError::Missing("key"))?;
                let by = words.next().and_then(|w| w.parse::<i64>().ok()).unwrap_or(1);
                match self.data.entry(key.to_string()).or_insert(Value::Int(0)) {
                    Value::Int(n) => { *n += by; Ok(Some(n.to_string())) }
                    _ => Err(CmdError::Type { key: key.to_string(), want: "a number" }),
                }
            }
            "push" => {
                let (Some(key), Some(item)) = (words.next(), words.next()) else { return Err(CmdError::Missing("key or item")) };
                let slot = self.data.entry(key.into()).or_insert_with(|| Value::List(vec![]));
                if let Value::List(items) = slot { items.push(item.parse().map(Value::Int).unwrap_or_else(|_| Value::Text(item.to_string()))); Ok(Some(format!("{} items", items.len()))) }
                else { Err(CmdError::Type { key: key.to_string(), want: "a list" }) }
            }
            "undo" => {
                let Some((key, old)) = self.undo.pop() else { return Ok(Some("nothing to undo".into())) };
                match old { Some(v) => { self.data.insert(key, v); } None => { self.data.remove(&key); } }
                Ok(None)
            }
            "keys" => Ok(Some(self.data.keys().cloned().collect::<Vec<_>>().join(","))),
            other => Err(CmdError::Unknown(other.to_string())),
        }
    }
}
fn main() {
    let mut s = Store::default();
    let script = "set a 5\nset name Ada Lovelace\nget name\nincr a 3\nincr name\npush l 1\npush l two\nget l\nset a 9\nundo\nget a\nfly\nset x\nkeys\nget nope\n\nundo\nundo\nundo\nkeys";
    for line in script.lines() {
        match s.run(line) {
            Ok(Some(out)) => println!("> {line}\n{out}"),
            Ok(None) => println!("> {line}\nok"),
            Err(e @ CmdError::Unknown(_)) => println!("> {line}\n!! {e}"),
            Err(e) => println!("> {line}\nerror: {e}"),
        }
    }
    let mut hits: Vec<_> = s.hits.into_iter().collect();
    hits.sort_by(|(a, x), (b, y)| y.cmp(x).then_with(|| a.cmp(b)));
    println!("{hits:?}");
}
