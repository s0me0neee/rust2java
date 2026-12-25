use std::collections::BTreeMap;
use std::fmt::Debug;

trait Shape: Debug {
    fn grow(&mut self, by: i32);
    fn size(&self) -> i32;
    fn boxed(&self) -> Box<dyn Shape>;
}

impl Clone for Box<dyn Shape> {
    fn clone(&self) -> Self {
        self.boxed()
    }
}

#[derive(Debug, Clone)]
struct Dot(i32);
#[derive(Debug, Clone)]
struct Many {
    all: Vec<Box<dyn Shape>>,
    top: Option<Box<dyn Shape>>,
}

impl Shape for Dot {
    fn grow(&mut self, by: i32) {
        self.0 += by;
    }
    fn size(&self) -> i32 {
        self.0
    }
    fn boxed(&self) -> Box<dyn Shape> {
        Box::new(self.clone())
    }
}

impl Shape for Many {
    fn grow(&mut self, by: i32) {
        self.all.iter_mut().for_each(|s| s.grow(by));
        if let Some(t) = &mut self.top {
            t.grow(by);
        }
    }
    fn size(&self) -> i32 {
        self.all.iter().map(|s| s.size()).sum::<i32>() + self.top.as_ref().map_or(0, |t| t.size())
    }
    fn boxed(&self) -> Box<dyn Shape> {
        Box::new(self.clone())
    }
}

fn main() {
    let one: Box<dyn Shape> = Box::new(Dot(1));
    let mut two = one.clone();
    two.grow(10);
    println!("{:?} {:?}", one, two);
    let list = vec![one, two];
    let mut group = Many { all: list.clone(), top: Some(list[0].clone()) };
    let before = group.clone();
    group.grow(100);
    println!("{:?} {} {} {}", list, group.size(), before.size(), list.iter().map(|s| s.size()).sum::<i32>());
    let mut by_name: BTreeMap<&str, Box<dyn Shape>> = BTreeMap::new();
    by_name.insert("g", Box::new(group));
    let kept = by_name.clone();
    by_name.get_mut("g").unwrap().grow(1);
    println!("{} {}", by_name["g"].size(), kept["g"].size());
}
