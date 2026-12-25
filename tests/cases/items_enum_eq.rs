use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
#[derive(Debug, Clone)]
enum Key {
    Id(u32),
    Name(String),
    Both { id: u32, note: String },
}
impl PartialEq for Key {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Key::Id(a), Key::Id(b)) => a == b,
            (Key::Name(a), Key::Name(b)) => a.eq_ignore_ascii_case(b),
            (Key::Both { id: a, .. }, Key::Both { id: b, .. }) => a == b,
            _ => false,
        }
    }
}
impl Eq for Key {}
#[derive(Debug, Clone, Copy)]
enum Op {
    Add,
    Num(f64),
}
impl PartialEq for Op {
    fn eq(&self, o: &Op) -> bool {
        match (self, o) {
            (Op::Add, Op::Add) => true,
            (Op::Num(a), Op::Num(b)) => (a - b).abs() < 0.01,
            _ => false,
        }
    }
}
struct Id {
    a: u32,
    tag: String,
}
impl PartialEq for Id {
    fn eq(&self, o: &Self) -> bool {
        self.a == o.a
    }
}
impl Eq for Id {}
impl Hash for Id {
    fn hash<H: Hasher>(&self, h: &mut H) {
        self.a.hash(h);
    }
}
fn main() {
    println!(
        "{} {} {}",
        Key::Id(1) == Key::Id(1),
        Key::Name("A".into()) == Key::Name("a".into()),
        Key::Id(1) != Key::Name("1".into())
    );
    println!(
        "{}",
        Key::Both {
            id: 1,
            note: "x".into()
        } == Key::Both {
            id: 1,
            note: "y".into()
        }
    );
    let v = vec![Key::Name("Bob".into())];
    println!("{}", v.contains(&Key::Name("BOB".into())));
    println!(
        "{} {} {}",
        Op::Num(1.0) == Op::Num(1.001),
        Op::Add == Op::Add,
        Op::Add == Op::Num(0.0)
    );
    let mut s = HashSet::new();
    s.insert(Id {
        a: 1,
        tag: "p".into(),
    });
    println!(
        "{} {}",
        s.insert(Id {
            a: 1,
            tag: "q".into()
        }),
        s.iter().next().unwrap().tag
    );
    let _m: HashMap<Id, i32> = HashMap::new();
}
