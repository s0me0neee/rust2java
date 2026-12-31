#[derive(Debug, Clone, PartialEq)]
enum J {
    Nil,
    N(i64),
    S(String),
    A(Vec<J>),
}
impl From<i64> for J {
    fn from(n: i64) -> Self {
        J::N(n)
    }
}
impl From<String> for J {
    fn from(s: String) -> Self {
        J::S(s)
    }
}
impl From<&str> for J {
    fn from(s: &str) -> Self {
        J::S(s.to_string())
    }
}
impl<T> From<Vec<T>> for J
where
    T: Into<J>,
{
    fn from(v: Vec<T>) -> Self {
        let mut out = Vec::new();
        for x in v {
            out.push(x.into());
        }
        J::A(out)
    }
}
impl<T: Into<J>> From<Option<T>> for J {
    fn from(v: Option<T>) -> Self {
        match v {
            Some(x) => x.into(),
            None => J::Nil,
        }
    }
}
impl<T: Into<J> + Clone> From<&[T]> for J {
    fn from(v: &[T]) -> Self {
        J::A(v.iter().cloned().map(|x| x.into()).collect())
    }
}
struct W {
    v: J,
}
fn wrap(j: impl Into<J>) -> W {
    W { v: j.into() }
}
fn main() {
    let v = vec![1i64, 2];
    println!("{:?}", J::from(v.clone()));
    println!("{:?}", J::from(&v[..1]));
    println!("{:?} {:?}", J::from(Some("x")), J::from(None::<i64>));
    println!("{:?}", wrap(vec![Some(1i64), None]).v);
    println!("{:?}", wrap(vec!["a", "b"]).v);
    let nested: Vec<J> = vec![vec![1i64], vec![2, 3]]
        .into_iter()
        .map(J::from)
        .collect();
    println!("{nested:?} {}", v.len());
    let keep: J = vec![J::Nil, J::N(3)].into();
    println!("{keep:?}");
}
