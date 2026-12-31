use std::any::Any;
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::fmt::Debug;
trait Shape: Debug { fn area(&self) -> f64; fn name(&self) -> String { format!("{:?}", self).split(|c: char| !c.is_alphanumeric()).next().unwrap_or("").to_lowercase() } fn scale(&mut self, k: f64); fn boxed_clone(&self) -> Box<dyn Shape>; fn as_any(&self) -> &dyn Any; }
#[derive(Debug, Clone)] struct Circle { r: f64 }
#[derive(Debug, Clone)] struct Rect { w: f64, h: f64 }
impl Shape for Circle { fn area(&self) -> f64 { std::f64::consts::PI * self.r.powi(2) } fn scale(&mut self, k: f64) { self.r *= k; } fn boxed_clone(&self) -> Box<dyn Shape> { Box::new(self.clone()) } fn as_any(&self) -> &dyn Any { self } }
impl Shape for Rect { fn area(&self) -> f64 { self.w * self.h } fn name(&self) -> String { if self.w == self.h { "square".into() } else { "rect".into() } } fn scale(&mut self, k: f64) { self.w *= k; self.h *= k; } fn boxed_clone(&self) -> Box<dyn Shape> { Box::new(self.clone()) } fn as_any(&self) -> &dyn Any { self } }
impl Clone for Box<dyn Shape> { fn clone(&self) -> Self { self.boxed_clone() } }
type Handler = Box<dyn Fn(&str, &mut Vec<String>) -> bool>;
#[derive(Default)]
struct Bus { handlers: BTreeMap<u8, Vec<Handler>>, queue: VecDeque<String> }
impl Bus {
    fn on(&mut self, prio: u8, h: impl Fn(&str, &mut Vec<String>) -> bool + 'static) -> &mut Self { self.handlers.entry(prio).or_default().push(Box::new(h)); self }
    fn emit(&mut self, e: impl Into<String>) { self.queue.push_back(e.into()); }
    fn drain(&mut self) -> Vec<String> {
        let mut log = vec![];
        while let Some(e) = self.queue.pop_front() {
            'event: for (p, hs) in self.handlers.iter().rev() { for h in hs { if h(&e, &mut log) { log.push(format!("[{p} stopped {e}]")); break 'event; } } }
        }
        log
    }
}
fn largest<'a>(shapes: &'a [Box<dyn Shape>]) -> Option<&'a dyn Shape> { shapes.iter().map(|s| s.as_ref()).max_by(|a, b| a.area().total_cmp(&b.area())) }
fn memo(cache: &mut HashMap<(u64, u64), u64>, n: u64, k: u64) -> u64 { if k == 0 || k == n { return 1; } if let Some(&v) = cache.get(&(n, k)) { return v; } let v = memo(cache, n - 1, k - 1) + memo(cache, n - 1, k); cache.insert((n, k), v); v }
fn compose<A, B, C>(f: impl Fn(A) -> B, g: impl Fn(B) -> C) -> impl Fn(A) -> C { move |x| g(f(x)) }
fn main() {
    let shapes: Vec<Box<dyn Shape>> = vec![Box::new(Circle { r: 1.5 }), Box::new(Rect { w: 2.0, h: 3.0 }), Box::new(Rect { w: 2.0, h: 2.0 })];
    let mut big = shapes.clone();
    for s in big.iter_mut() { s.scale(2.0); }
    for (a, b) in shapes.iter().zip(&big) { println!("{:<7}{:>8.3}{:>9.3}", a.name(), a.area(), b.area()); }
    println!("{:?}", largest(&shapes).map(|s| s.name()));
    let circles = big.iter().filter_map(|s| s.as_any().downcast_ref::<Circle>()).map(|c| c.r).collect::<Vec<_>>();
    println!("{circles:?}");
    let mut bus = Bus::default();
    let prefix = String::from("log");
    bus.on(1, move |e, out| { out.push(format!("{prefix}:{e}")); false }).on(9, |e, out| { if e.starts_with("bad") { out.push("blocked".into()); true } else { false } });
    bus.on(1, |e, out| { out.push(e.len().to_string()); true });
    for e in ["hello", "bad idea"] { bus.emit(e); }
    bus.emit(format!("n={}", 3));
    println!("{}", bus.drain().join(" "));
    println!("{}", memo(&mut HashMap::new(), 30, 12));
    let f = compose(|x: i32| x + 1, |y: i32| format!("<{y}>"));
    println!("{} {}", f(1), compose(f, |s: String| s.len())(99));
}
