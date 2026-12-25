use std::fmt::Display;

#[derive(Debug, Clone, PartialEq)]
enum Value {
    Int(i64),
    Text(String),
    List(Vec<Value>),
}

impl From<i64> for Value {
    fn from(n: i64) -> Self {
        Value::Int(n)
    }
}
impl From<&str> for Value {
    fn from(s: &str) -> Self {
        Value::Text(s.to_string())
    }
}
impl From<Vec<Value>> for Value {
    fn from(v: Vec<Value>) -> Self {
        Value::List(v)
    }
}

#[derive(Debug, Default)]
struct User {
    name: String,
    nick: Option<String>,
    tags: Vec<Value>,
    score: f64,
}

impl User {
    fn new(name: impl Into<String>) -> Self {
        Self { name: name.into(), ..Default::default() }
    }
    fn nick(mut self, nick: impl Into<Option<String>>) -> Self {
        self.nick = nick.into();
        self
    }
    fn tag<V: Into<Value>>(mut self, v: V) -> Self {
        self.tags.push(v.into());
        self
    }
    fn score<N>(mut self, n: N) -> Self
    where
        N: Into<f64> + Copy,
    {
        self.score += n.into() * 2.0;
        self
    }
}

fn wide(n: impl Into<i64>, base: impl Into<u64>) -> String {
    let n: i64 = n.into();
    format!("{} {}", n * 3_000_000_000, base.into() + 1)
}

fn shout<S: Into<String>>(s: S) -> String {
    let mut s = s.into();
    s.push('!');
    s.to_uppercase()
}

fn twice<S: Into<String>>(s: S) -> String {
    shout(shout(s))
}

fn ratio<T: Into<f64> + Display + Copy>(a: T, b: T) -> String {
    format!("{a}/{b} = {:.3}", a.into() / b.into())
}

fn names<S: Into<String>>(all: Vec<S>) -> Vec<String> {
    all.into_iter().map(Into::into).collect()
}

fn main() {
    let user = User::new("ann").nick("a".to_string()).tag(5).tag("x").tag(vec![Value::Int(1)]).score(2).score(0.5f32);
    println!("{user:?}");
    let owned = String::from("bob");
    println!("{:?}", User::new(owned.clone()).nick(None).tag(Value::from("v")));
    println!("{} | {}", wide(7u8, 'a'), wide(-2, 250u8));
    println!("{} {} {}", shout('c'), shout(owned), twice("hey"));
    println!("{} {}", ratio(1, 3), ratio(1.0, 8.0));
    println!("{:?} {:?}", names(vec!["p", "q"]), names(vec!['r']));
    let wide_nums: Vec<i64> = vec![1i32, 2, 3].into_iter().map(Into::into).collect();
    let texts: Vec<Value> = ["a", "b"].into_iter().map(Into::into).collect();
    println!("{wide_nums:?} {texts:?}");
}
