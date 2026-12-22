// Generic traits and associated types implemented for primitive and object types.
trait Conv<T> {
    fn get(&self) -> T;
    fn put(&mut self, x: T);
    fn all(&self) -> Vec<T> {
        vec![self.get(), self.get()]
    }
}

struct Num {
    v: i64,
}

impl Conv<i64> for Num {
    fn get(&self) -> i64 {
        self.v
    }
    fn put(&mut self, x: i64) {
        self.v = x * 2;
    }
}

struct Name {
    s: String,
}

impl Conv<String> for Name {
    fn get(&self) -> String {
        self.s.clone()
    }
    fn put(&mut self, x: String) {
        self.s = x.to_uppercase();
    }
}

trait Shape {
    type Out;
    fn area(&self) -> Self::Out;
    fn grow(&mut self, by: Self::Out);
    fn pair(&self) -> (Self::Out, Self::Out) {
        (self.area(), self.area())
    }
}

struct Sq(u32);

impl Shape for Sq {
    type Out = u32;
    fn area(&self) -> u32 {
        self.0 * self.0
    }
    fn grow(&mut self, by: u32) {
        self.0 += by;
    }
}

struct Label(String);

impl Shape for Label {
    type Out = String;
    fn area(&self) -> String {
        format!("<{}>", self.0)
    }
    fn grow(&mut self, by: String) {
        self.0.push_str(&by);
    }
}

fn bigger(s: &dyn Shape<Out = u32>, t: &dyn Shape<Out = u32>) -> bool {
    s.area() > t.area()
}

fn area_of<X: Shape>(x: &X) -> X::Out {
    x.area()
}

fn twice<T: Conv<i64>>(c: &T) -> i64 {
    c.get() * 2
}

fn main() {
    let mut a = Num { v: 1 };
    a.put(150);
    let b = Num { v: 300 };
    println!("{} {} {:?} {}", a.get(), a.get() == b.get(), a.all(), twice(&a));
    let mut n = Name { s: "x".into() };
    n.put("ann".into());
    println!("{} {:?}", n.get(), n.all());

    let mut s = Sq(12);
    let t = Sq(13);
    println!("{} {}", s.area() == t.area(), bigger(&t, &s));
    s.grow(1);
    println!("{} {:?} {}", s.area() == t.area(), s.pair(), area_of(&s) + 1);
    let mut l = Label("a".into());
    l.grow("b".into());
    println!("{} {:?}", area_of(&l), l.pair());
}
