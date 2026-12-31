use std::str::FromStr;
#[derive(Debug, Clone, PartialEq)]
enum V {
    I(i64),
    U(u64),
    F(f64),
    S(String),
    L(Vec<i32>),
}
macro_rules! ints { ($($t:ty),*) => { $(impl From<$t> for V { fn from(n: $t) -> Self { V::I(n as i64) } })* } }
ints!(i8, i16, i32, u8, u16, u32, i64);
impl From<u64> for V {
    fn from(n: u64) -> Self {
        V::U(n)
    }
}
impl From<f64> for V {
    fn from(n: f64) -> Self {
        V::F(n)
    }
}
impl From<String> for V {
    fn from(s: String) -> Self {
        V::S(s)
    }
}
impl From<&str> for V {
    fn from(s: &str) -> Self {
        V::from(s.to_uppercase())
    }
}
impl From<Vec<i32>> for V {
    fn from(v: Vec<i32>) -> Self {
        V::L(v)
    }
}
impl From<Vec<String>> for V {
    fn from(v: Vec<String>) -> Self {
        V::S(v.join("+"))
    }
}
#[derive(Debug, PartialEq, Clone, Copy)]
struct Even(i32);
impl TryFrom<i32> for Even {
    type Error = String;
    fn try_from(n: i32) -> Result<Self, String> {
        if n % 2 == 0 {
            Ok(Even(n))
        } else {
            Err(format!("{n} is odd"))
        }
    }
}
impl TryFrom<u8> for Even {
    type Error = String;
    fn try_from(n: u8) -> Result<Self, String> {
        Even::try_from(n as i32 * 2)
    }
}
impl TryFrom<&str> for Even {
    type Error = String;
    fn try_from(s: &str) -> Result<Self, String> {
        s.parse::<i32>().map_err(|_| "nan".to_string())?.try_into()
    }
}
impl FromStr for Even {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        Even::try_from(s)
    }
}
struct Meters(f64);
struct Feet(f64);
impl From<Feet> for Meters {
    fn from(f: Feet) -> Self {
        Meters(f.0 * 0.3048)
    }
}
impl From<&Feet> for Meters {
    fn from(f: &Feet) -> Self {
        Meters(f.0 * 0.3048 + 1.0)
    }
}
fn show(v: impl Into<V>) -> String {
    format!("{:?}", v.into())
}
fn main() {
    println!(
        "{:?} {:?} {:?} {:?}",
        V::from(-3i8),
        V::from(200u8),
        V::from(7u32),
        V::from(9i64)
    );
    println!("{:?} {:?}", V::from(u64::MAX), V::from(1.5));
    println!(
        "{} {} {}",
        show("abc"),
        show(String::from("abc")),
        show(u64::MAX - 1)
    );
    println!(
        "{} {}",
        show(vec![1, 2]),
        show(vec!["a".to_string(), "b".to_string()])
    );
    let vs: Vec<V> = vec!["p", "q"].into_iter().map(V::from).collect();
    let us: Vec<V> = vec![1u64, 2].into_iter().map(Into::into).collect();
    println!("{vs:?} {us:?}");
    let a: Result<Even, _> = 7i32.try_into();
    let b: Result<Even, _> = 7u8.try_into();
    println!(
        "{a:?} {b:?} {:?} {:?} {:?}",
        Even::try_from("12"),
        "x".parse::<Even>(),
        Even::from_str("5")
    );
    let f = Feet(10.0);
    let m: Meters = (&f).into();
    let n: Meters = f.into();
    println!("{:.3} {:.3}", m.0, n.0);
}
