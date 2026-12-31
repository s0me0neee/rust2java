use std::collections::BTreeMap;
#[derive(Debug, Clone, PartialEq)]
enum Data {
    Null,
    Num(f64),
    Str(String),
    List(Vec<Data>),
    Map(BTreeMap<String, Data>),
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
impl From<bool> for Data {
    fn from(b: bool) -> Self {
        if b { Data::Num(1.0) } else { Data::Null }
    }
}
impl<T: Into<Data>> From<Vec<T>> for Data {
    fn from(v: Vec<T>) -> Self {
        Data::List(v.into_iter().map(Into::into).collect())
    }
}
fn obj<V: Into<Data>>(k: &str, v: V) -> Data {
    let mut m = BTreeMap::new();
    m.insert(k.to_string(), v.into());
    Data::Map(m)
}
fn main() {
    let a: Data = vec![1, 2, 3].into();
    let b: Data = vec!["x", "y"].into();
    let c: Data = vec![vec![1], vec![]].into();
    println!("{a:?}\n{b:?}\n{c:?}");
    println!("{:?} {:?}", obj("k", 7), obj("z", vec!["q"]));
    let d: Vec<Data> = ["a", "b"].into_iter().map(Into::into).collect();
    let e: Vec<Data> = vec![true, false].into_iter().map(Data::from).collect();
    println!("{d:?} {e:?}");
}
