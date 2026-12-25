// Trait objects with generics, supertraits, default methods, dyn comparison and registries of factories.
use std::any::Any;
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::fmt::{self, Debug, Display, Write as _};

trait Named {
    fn name(&self) -> Cow<'_, str>;
}

trait Shape: Named + Debug {
    fn area(&self) -> f64;
    fn scale(&mut self, k: f64);
    fn boxed_clone(&self) -> Box<dyn Shape>;
    fn as_any(&self) -> &dyn Any;
    fn describe(&self) -> String {
        format!("{} with area {:.2}", self.name(), self.area())
    }
}

impl Clone for Box<dyn Shape> {
    fn clone(&self) -> Self {
        self.boxed_clone()
    }
}

impl PartialEq for dyn Shape {
    fn eq(&self, other: &dyn Shape) -> bool {
        self.name() == other.name() && (self.area() - other.area()).abs() < 1e-9
    }
}

#[derive(Debug, Clone)]
struct Circle(f64);

#[derive(Debug, Clone)]
struct Polygon {
    points: Vec<(f64, f64)>,
}

#[derive(Debug, Clone)]
struct Group {
    label: String,
    members: Vec<Box<dyn Shape>>,
}

impl Named for Circle {
    fn name(&self) -> Cow<'_, str> {
        "circle".into()
    }
}
impl Named for Polygon {
    fn name(&self) -> Cow<'_, str> {
        match self.points.len() {
            3 => Cow::Borrowed("triangle"),
            4 => Cow::Borrowed("quad"),
            n => Cow::Owned(format!("{n}-gon")),
        }
    }
}
impl Named for Group {
    fn name(&self) -> Cow<'_, str> {
        Cow::Borrowed(&self.label)
    }
}

impl Shape for Circle {
    fn area(&self) -> f64 {
        std::f64::consts::PI * self.0.powi(2)
    }
    fn scale(&mut self, k: f64) {
        self.0 *= k;
    }
    fn boxed_clone(&self) -> Box<dyn Shape> {
        Box::new(self.clone())
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}

impl Shape for Polygon {
    fn area(&self) -> f64 {
        let next = self.points.iter().cycle().skip(1);
        let twice: f64 = self.points.iter().zip(next).map(|((x1, y1), (x2, y2))| x1 * y2 - x2 * y1).sum();
        twice.abs() / 2.0
    }
    fn scale(&mut self, k: f64) {
        for (x, y) in &mut self.points {
            *x *= k;
            *y *= k;
        }
    }
    fn boxed_clone(&self) -> Box<dyn Shape> {
        Box::new(self.clone())
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}

impl Shape for Group {
    fn area(&self) -> f64 {
        self.members.iter().map(|m| m.area()).sum()
    }
    fn scale(&mut self, k: f64) {
        self.members.iter_mut().for_each(|m| m.scale(k));
    }
    fn boxed_clone(&self) -> Box<dyn Shape> {
        Box::new(self.clone())
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn describe(&self) -> String {
        let mut s = format!("group {}:", self.label);
        for m in &self.members {
            write!(s, " <{}>", m.describe()).unwrap();
        }
        s
    }
}

type Factory = Box<dyn Fn(&[f64]) -> Result<Box<dyn Shape>, BuildError>>;

#[derive(Debug, PartialEq)]
enum BuildError {
    Arity { want: &'static str, got: usize },
    Unknown(String),
    Number(std::num::ParseFloatError),
}

impl Display for BuildError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BuildError::Arity { want, got } => write!(f, "expected {want} numbers, got {got}"),
            BuildError::Unknown(s) => write!(f, "unknown shape {s}"),
            BuildError::Number(e) => write!(f, "{e}"),
        }
    }
}

struct Registry {
    factories: BTreeMap<&'static str, Factory>,
}

impl Registry {
    fn standard() -> Self {
        let mut factories: BTreeMap<&'static str, Factory> = BTreeMap::new();
        factories.insert("circle", Box::new(|a| match a {
            [r] => Ok(Box::new(Circle(*r))),
            _ => Err(BuildError::Arity { want: "1", got: a.len() }),
        }));
        factories.insert("poly", Box::new(|a| {
            if a.len() < 6 || a.len() % 2 == 1 {
                return Err(BuildError::Arity { want: "6, 8, ..", got: a.len() });
            }
            Ok(Box::new(Polygon { points: a.chunks(2).map(|p| (p[0], p[1])).collect() }))
        }));
        Registry { factories }
    }

    fn build(&self, spec: &str) -> Result<Box<dyn Shape>, BuildError> {
        let mut words = spec.split(' ');
        let kind = words.next().unwrap_or("");
        let args = words.map(str::parse::<f64>).collect::<Result<Vec<_>, _>>().map_err(BuildError::Number)?;
        let factory = self.factories.get(kind).ok_or_else(|| BuildError::Unknown(kind.to_string()))?;
        factory(&args)
    }
}

fn main() {
    let registry = Registry::standard();
    println!("{:?}", registry.factories.keys().collect::<Vec<_>>());
    let mut shapes = Vec::new();
    for spec in ["circle 1.5", "poly 0 0 4 0 0 3", "poly 0 0 2 0 2 2 0 2", "circle", "hexagon 1", "circle x", "poly 1 2 3"] {
        match registry.build(spec) {
            Ok(s) => shapes.push(s),
            Err(e) => println!("{spec}: {e}"),
        }
    }
    let copy = Group { label: "all".to_string(), members: shapes.clone() };
    for s in shapes.iter_mut() {
        s.scale(2.0);
        println!("{}", s.describe());
    }
    println!("{}", copy.describe());
    shapes.push(Box::new(copy));
    shapes.sort_by(|a, b| b.area().total_cmp(&a.area()));
    println!("{}", shapes.iter().map(|s| s.name().into_owned()).collect::<Vec<_>>().join(" > "));
    let circles = shapes.iter().filter(|s| s.as_any().is::<Circle>()).count();
    let radius = shapes.iter().find_map(|s| s.as_any().downcast_ref::<Circle>()).map(|c| c.0);
    println!("{circles} circles, first radius {radius:?}");
    println!("{} {}", *shapes[0] == *shapes[0], *shapes[0] == *shapes[1]);
    println!("{:?}", shapes[2]);
    let biggest: &dyn Shape = shapes.iter().map(|b| b.as_ref()).max_by(|a, b| a.area().partial_cmp(&b.area()).unwrap()).unwrap();
    println!("{:.1}", biggest.area());
}
