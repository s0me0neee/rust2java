use std::fmt;
enum Value { Null, Int(i64), Text(String), Flag(bool) }
impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Null => f.pad("NULL"),
            Value::Int(n) => fmt::Display::fmt(n, f),
            Value::Text(s) => f.pad(s),
            Value::Flag(b) => f.pad(if *b { "yes" } else { "no" }),
        }
    }
}
fn main() {
    let row = [Value::Null, Value::Int(-42), Value::Text("ab".into()), Value::Flag(true)];
    for w in [3, 6] {
        let cells: Vec<String> = row.iter().map(|v| format!("{v:w$}")).collect();
        println!("[{}]", cells.join("|"));
    }
    for v in &row { println!("[{v:>6}] [{v:<6}] [{v:*^7}] {v}"); }
}
