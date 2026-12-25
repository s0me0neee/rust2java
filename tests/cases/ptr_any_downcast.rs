use std::any::Any;
#[derive(Debug, Clone, PartialEq)]
struct P {
    x: i32,
}
trait Comp {
    fn name(&self) -> String;
    fn as_any(&self) -> &dyn Any;
    fn as_any_mut(&mut self) -> &mut dyn Any;
}
struct A {
    n: i32,
}
struct B;
impl Comp for A {
    fn name(&self) -> String {
        "A".into()
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}
impl Comp for B {
    fn name(&self) -> String {
        "B".into()
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}
fn show(v: &dyn Any) -> String {
    if let Some(i) = v.downcast_ref::<i32>() {
        format!("int {}", i + 1)
    } else if let Some(s) = v.downcast_ref::<String>() {
        format!("string {s}")
    } else if let Some(p) = v.downcast_ref::<P>() {
        format!("P {}", p.x)
    } else if v.is::<f64>() {
        "float".to_string()
    } else {
        "unknown".to_string()
    }
}
fn main() {
    let vs: Vec<Box<dyn Any>> = vec![
        Box::new(5i32),
        Box::new("hi".to_string()),
        Box::new(P { x: 3 }),
        Box::new(2.5f64),
        Box::new('c'),
    ];
    for v in &vs {
        println!("{}", show(v.as_ref()));
    }
    println!("{}", show(&41i32));
    let mut comps: Vec<Box<dyn Comp>> = vec![Box::new(A { n: 7 }), Box::new(B)];
    for c in &comps {
        match c.as_any().downcast_ref::<A>() {
            Some(a) => println!("{} n={}", c.name(), a.n),
            None => println!("{} not A", c.name()),
        }
    }
    if let Some(a) = comps[0].as_any_mut().downcast_mut::<A>() {
        a.n += 10;
    }
    println!("{}", comps[0].as_any().downcast_ref::<A>().unwrap().n);
    let b: Box<dyn Any> = Box::new(P { x: 9 });
    match b.downcast::<P>() {
        Ok(p) => println!("got {}", p.x),
        Err(_) => println!("no"),
    }
    let b: Box<dyn Any> = Box::new(8i32);
    println!("{}", b.downcast::<String>().is_err());
}
