use std::collections::BTreeMap;
use std::fmt;

#[derive(Debug, Clone)]
enum Node {
    Text(String),
    Var { path: Vec<String>, filters: Vec<Filter> },
    If { cond: Vec<String>, then: Vec<Node>, otherwise: Vec<Node> },
    For { var: String, list: Vec<String>, body: Vec<Node> },
}

#[derive(Debug, Clone, PartialEq)]
enum Filter {
    Upper,
    Trim,
    Pad(usize),
    Default(String),
}

#[derive(Debug, Clone)]
enum Data {
    Null,
    Num(f64),
    Str(String),
    List(Vec<Data>),
    Map(BTreeMap<String, Data>),
}

impl Data {
    fn truthy(&self) -> bool {
        match self {
            Data::Null => false,
            Data::Num(n) => *n != 0.0,
            Data::Str(s) => !s.is_empty(),
            Data::List(l) => !l.is_empty(),
            Data::Map(m) => !m.is_empty(),
        }
    }
}

impl From<&str> for Data {
    fn from(s: &str) -> Self {
        Data::Str(s.to_string())
    }
}
impl From<i32> for Data {
    fn from(n: i32) -> Self {
        Data::Num(n.into())
    }
}
impl<T: Into<Data>> From<Vec<T>> for Data {
    fn from(v: Vec<T>) -> Self {
        Data::List(v.into_iter().map(Into::into).collect())
    }
}

impl fmt::Display for Data {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Data::Null => Ok(()),
            Data::Num(n) => write!(f, "{n}"),
            Data::Str(s) => write!(f, "{s}"),
            Data::List(l) => write!(f, "<list of {}>", l.len()),
            Data::Map(m) => write!(f, "<map of {}>", m.len()),
        }
    }
}

#[derive(Debug)]
struct TemplateError(String);

type Result<T> = std::result::Result<T, TemplateError>;

struct Parser<'a> {
    rest: &'a str,
}

impl<'a> Parser<'a> {
    fn next_tag(&mut self) -> Result<Option<(&'a str, Option<&'a str>)>> {
        if self.rest.is_empty() {
            return Ok(None);
        }
        let Some(open) = self.rest.find("{{") else {
            let text = std::mem::take(&mut self.rest);
            return Ok(Some((text, None)));
        };
        let after = &self.rest[open + 2..];
        let close = after.find("}}").ok_or_else(|| TemplateError("unclosed tag".to_string()))?;
        let text = &self.rest[..open];
        self.rest = &after[close + 2..];
        Ok(Some((text, Some(after[..close].trim()))))
    }

    fn block(&mut self, terminators: &[&str]) -> Result<(Vec<Node>, &'a str)> {
        let mut nodes = Vec::new();
        while let Some((text, tag)) = self.next_tag()? {
            if !text.is_empty() {
                nodes.push(Node::Text(text.to_string()));
            }
            let Some(tag) = tag else { break };
            if terminators.contains(&tag) {
                return Ok((nodes, tag));
            }
            let words: Vec<&str> = tag.split_whitespace().collect();
            match words[..] {
                ["if", cond] => {
                    let (then, end) = self.block(&["else", "end"])?;
                    let otherwise = if end == "else" { self.block(&["end"])?.0 } else { Vec::new() };
                    nodes.push(Node::If { cond: path(cond), then, otherwise });
                }
                ["for", var, "in", list] => {
                    let (body, _) = self.block(&["end"])?;
                    nodes.push(Node::For { var: var.to_string(), list: path(list), body });
                }
                [] => return Err(TemplateError("empty tag".into())),
                _ => {
                    let mut parts = tag.split('|').map(str::trim);
                    let name = parts.next().unwrap();
                    let filters = parts.map(filter).collect::<Result<Vec<_>>>()?;
                    nodes.push(Node::Var { path: path(name), filters });
                }
            }
        }
        if terminators.is_empty() {
            Ok((nodes, ""))
        } else {
            Err(TemplateError(format!("missing {}", terminators.join(" or "))))
        }
    }
}

fn path(s: &str) -> Vec<String> {
    s.split('.').map(String::from).collect()
}

fn filter(spec: &str) -> Result<Filter> {
    match spec.split_once(':') {
        None if spec == "upper" => Ok(Filter::Upper),
        None if spec == "trim" => Ok(Filter::Trim),
        Some(("pad", n)) => n.parse().map(Filter::Pad).map_err(|e| TemplateError(format!("pad: {e}"))),
        Some(("default", text)) => Ok(Filter::Default(text.to_string())),
        _ => Err(TemplateError(format!("unknown filter {spec}"))),
    }
}

struct Scope<'p> {
    vars: BTreeMap<String, Data>,
    parent: Option<&'p Scope<'p>>,
}

impl<'p> Scope<'p> {
    fn lookup(&self, path: &[String]) -> Data {
        let Some((head, tail)) = path.split_first() else { return Data::Null };
        match (self.vars.get(head), self.parent) {
            (Some(data), _) => tail.iter().fold(data.clone(), |d, key| match d {
                Data::Map(mut m) => m.remove(key).unwrap_or(Data::Null),
                _ => Data::Null,
            }),
            (None, Some(parent)) => parent.lookup(path),
            (None, None) => Data::Null,
        }
    }
}

fn render(nodes: &[Node], scope: &Scope, out: &mut String) {
    for node in nodes {
        match node {
            Node::Text(t) => out.push_str(t),
            Node::Var { path, filters } => {
                let mut text = scope.lookup(path).to_string();
                for f in filters {
                    text = match f {
                        Filter::Upper => text.to_uppercase(),
                        Filter::Trim => text.trim().to_string(),
                        Filter::Pad(n) => format!("{text:>width$}", width = *n),
                        Filter::Default(d) if text.is_empty() => d.clone(),
                        Filter::Default(_) => text,
                    };
                }
                out.push_str(&text);
            }
            Node::If { cond, then, otherwise } => {
                let branch = if scope.lookup(cond).truthy() { then } else { otherwise };
                render(branch, scope, out);
            }
            Node::For { var, list, body } => {
                if let Data::List(items) = scope.lookup(list) {
                    for (i, item) in items.into_iter().enumerate() {
                        let mut vars = BTreeMap::new();
                        vars.insert(var.clone(), item);
                        vars.insert("index".to_string(), Data::from(i as i32 + 1));
                        render(body, &Scope { vars, parent: Some(scope) }, out);
                    }
                }
            }
        }
    }
}

fn run(template: &str, vars: BTreeMap<String, Data>) -> Result<String> {
    let mut parser = Parser { rest: template };
    let (nodes, _) = parser.block(&[])?;
    let mut out = String::new();
    render(&nodes, &Scope { vars, parent: None }, &mut out);
    Ok(out)
}

fn main() {
    let ann = BTreeMap::from([("name".to_string(), Data::from("ann")), ("age".to_string(), Data::from(31))]);
    let bob = BTreeMap::from([("name".to_string(), Data::from(" bob "))]);
    let vars = BTreeMap::from([
        ("title".to_string(), Data::from("people")),
        ("users".to_string(), Data::List(vec![Data::Map(ann), Data::Map(bob)])),
        ("tags".to_string(), Data::from(vec!["x", "y", ""])),
    ]);
    let page = "== {{ title | upper }} ==
{{ for u in users }}{{ index }}. {{ u.name | trim | pad:6 }} ({{ u.age | default:unknown }})
{{ end }}{{ if tags }}tags:{{ for t in tags }} {{ t | default:- }}{{ end }}{{ else }}none{{ end }}
{{ if missing }}yes{{ else }}no{{ end }} {{ users }} {{ users.name }}|";
    println!("{}", run(page, vars.clone()).unwrap());
    for bad in ["{{ if x }}open", "{{ x | shout }}", "{{ x", "{{ x | pad:a }}", "{{}}"] {
        match run(bad, BTreeMap::new()) {
            Ok(s) => println!("ok {s}"),
            Err(TemplateError(msg)) => println!("error: {msg}"),
        }
    }
}
