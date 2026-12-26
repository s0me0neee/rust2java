use std::collections::BTreeMap;
use std::iter::Peekable;
use std::str::Chars;

#[derive(Debug, Clone, PartialEq)]
enum Json {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(BTreeMap<String, Json>),
}

struct Parser<'a> {
    chars: Peekable<Chars<'a>>,
}

impl<'a> Parser<'a> {
    fn new(src: &'a str) -> Self {
        Parser { chars: src.chars().peekable() }
    }

    fn ws(&mut self) {
        while self.chars.peek().is_some_and(|c| c.is_whitespace()) {
            self.chars.next();
        }
    }

    fn expect(&mut self, want: char) -> Result<(), String> {
        self.ws();
        match self.chars.next() {
            Some(c) if c == want => Ok(()),
            Some(c) => Err(format!("expected '{want}', got '{c}'")),
            None => Err(format!("expected '{want}', got end of input")),
        }
    }

    fn word(&mut self, word: &str, value: Json) -> Result<Json, String> {
        for w in word.chars() {
            if self.chars.next() != Some(w) {
                return Err(format!("bad literal, wanted {word}"));
            }
        }
        Ok(value)
    }

    fn string(&mut self) -> Result<String, String> {
        self.expect('"')?;
        let mut out = String::new();
        loop {
            match self.chars.next().ok_or("unterminated string")? {
                '"' => break Ok(out),
                '\\' => match self.chars.next() {
                    Some('n') => out.push('\n'),
                    Some('t') => out.push('\t'),
                    Some('u') => {
                        let hex: String = self.chars.by_ref().take(4).collect();
                        let code = u32::from_str_radix(&hex, 16).map_err(|e| e.to_string())?;
                        out.push(char::from_u32(code).unwrap_or('?'));
                    }
                    Some(c) => out.push(c),
                    None => return Err("dangling escape".to_string()),
                },
                c => out.push(c),
            }
        }
    }

    fn value(&mut self) -> Result<Json, String> {
        self.ws();
        match self.chars.peek().copied() {
            None => Err("unexpected end".into()),
            Some('n') => self.word("null", Json::Null),
            Some('t') => self.word("true", Json::Bool(true)),
            Some('f') => self.word("false", Json::Bool(false)),
            Some('"') => self.string().map(Json::Str),
            Some('[') => {
                self.chars.next();
                let mut items = vec![];
                loop {
                    self.ws();
                    if self.chars.next_if_eq(&']').is_some() {
                        return Ok(Json::Arr(items));
                    }
                    if !items.is_empty() {
                        self.expect(',')?;
                    }
                    items.push(self.value()?);
                }
            }
            Some('{') => {
                self.chars.next();
                let mut map = BTreeMap::new();
                loop {
                    self.ws();
                    if self.chars.next_if_eq(&'}').is_some() {
                        return Ok(Json::Obj(map));
                    }
                    if !map.is_empty() {
                        self.expect(',')?;
                        self.ws();
                    }
                    let key = self.string()?;
                    self.expect(':')?;
                    map.insert(key, self.value()?);
                }
            }
            Some(c) if c == '-' || c.is_ascii_digit() => {
                let mut text = String::new();
                while let Some(c) = self.chars.next_if(|c| c.is_ascii_digit() || "+-.eE".contains(*c)) {
                    text.push(c);
                }
                text.parse().map(Json::Num).map_err(|e| format!("{text}: {e}"))
            }
            Some(c) => Err(format!("unexpected '{c}'")),
        }
    }
}

impl Json {
    fn parse(src: &str) -> Result<Json, String> {
        let mut p = Parser::new(src);
        let v = p.value()?;
        p.ws();
        match p.chars.next() {
            None => Ok(v),
            Some(c) => Err(format!("trailing '{c}'")),
        }
    }

    fn get(&self, path: &str) -> Option<&Json> {
        path.split('.').filter(|s| !s.is_empty()).try_fold(self, |node, step| match node {
            Json::Obj(m) => m.get(step),
            Json::Arr(a) => a.get(step.parse::<usize>().ok()?),
            _ => None,
        })
    }

    fn write(&self, out: &mut String, depth: usize) {
        let pad = "  ".repeat(depth + 1);
        match self {
            Json::Null => out.push_str("null"),
            Json::Bool(b) => out.push_str(&b.to_string()),
            Json::Num(n) => out.push_str(&format!("{n}")),
            Json::Str(s) => out.push_str(&format!("{s:?}")),
            Json::Arr(a) if a.is_empty() => out.push_str("[]"),
            Json::Arr(a) => {
                out.push_str("[\n");
                for (i, v) in a.iter().enumerate() {
                    out.push_str(&pad);
                    v.write(out, depth + 1);
                    out.push_str(if i + 1 < a.len() { ",\n" } else { "\n" });
                }
                *out += &"  ".repeat(depth);
                out.push(']');
            }
            Json::Obj(m) => {
                out.push('{');
                let mut first = true;
                for (k, v) in m {
                    if !first {
                        out.push(',');
                    }
                    first = false;
                    out.push('\n');
                    out.push_str(&pad);
                    out.push_str(&format!("\"{k}\": "));
                    v.write(out, depth + 1);
                }
                out.push('\n');
                *out += &"  ".repeat(depth);
                out.push('}');
            }
        }
    }

    fn depth(&self) -> usize {
        match self {
            Json::Arr(a) => 1 + a.iter().map(Json::depth).max().unwrap_or(0),
            Json::Obj(m) => 1 + m.values().map(|v| v.depth()).max().unwrap_or(0),
            _ => 0,
        }
    }
}

fn main() {
    let src = r#" {"name": "box", "size": [1, 2.5, -3e2], "tags": [], "meta": {"ok": true, "by": null, "note": "a\tb\u0041"}} "#;
    let doc = Json::parse(src).unwrap();
    let mut out = String::new();
    doc.write(&mut out, 0);
    println!("{out}");
    println!("depth {}", doc.depth());
    for path in ["name", "size.1", "size.9", "meta.note", "meta.ok.x", ""] {
        match doc.get(path) {
            Some(Json::Obj(m)) => println!("{path:?} -> object with {:?}", m.keys().collect::<Vec<_>>()),
            Some(v) => println!("{path:?} -> {v:?}"),
            None => println!("{path:?} -> nothing"),
        }
    }
    for bad in ["[1, 2", "{\"a\" 1}", "tru", "[1] x", "-", "\"abc"] {
        println!("{bad:<9} => {}", Json::parse(bad).unwrap_err());
    }
}
