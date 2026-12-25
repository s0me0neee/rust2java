use std::fmt;

#[derive(Debug, Clone, PartialEq)]
struct Circle {
    r: i32,
}

#[derive(Debug, Clone, PartialEq)]
enum Expr {
    Num(i32),
    Add(Box<Expr>, Box<Expr>),
}

#[derive(Debug, Clone, PartialEq)]
enum Stmt {
    Expr(Expr),
    Let { name: String, value: Expr },
    Circle(Circle),
    Block(Vec<Stmt>),
}

trait Area {
    fn area(&self) -> i32;
}

impl Area for Circle {
    fn area(&self) -> i32 {
        3 * self.r * self.r
    }
}

enum Shape {
    Circle(Circle),
    Area(Box<dyn Area>),
}

impl Shape {
    fn size(&self) -> i32 {
        match self {
            Shape::Circle(c) => c.area(),
            Shape::Area(a) => a.area() + 1,
        }
    }
    fn grown(&self) -> Option<Circle> {
        match self {
            Shape::Circle(c) => Some(Circle { r: c.r + 1 }),
            Shape::Area(_) => None,
        }
    }
}

impl Expr {
    fn eval(&self) -> i32 {
        match self {
            Expr::Num(n) => *n,
            Expr::Add(a, b) => a.eval() + b.eval(),
        }
    }
}

impl Stmt {
    fn parts(&self) -> Vec<Expr> {
        match self {
            Stmt::Expr(e) | Stmt::Let { value: e, .. } => vec![e.clone()],
            Stmt::Circle(Circle { r }) => vec![Expr::Num(*r)],
            Stmt::Block(b) => b.iter().flat_map(|s| s.parts()).collect(),
        }
    }
    fn wrap(e: Expr) -> Self {
        Stmt::Block(vec![Stmt::Expr(Expr::Add(Box::new(e.clone()), Box::new(e)))])
    }
}

impl fmt::Display for Stmt {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let total: i32 = self.parts().iter().map(Expr::eval).sum();
        write!(f, "<{total}>")
    }
}

fn main() {
    let s = Stmt::wrap(Expr::Num(4));
    println!("{s} {:?}", s);
    let l = Stmt::Let { name: "x".into(), value: Expr::Num(2) };
    println!("{l} {:?} {}", l.parts(), l == l.clone());
    println!("{}", Stmt::Circle(Circle { r: 5 }));
    for s in [Shape::Circle(Circle { r: 2 }), Shape::Area(Box::new(Circle { r: 1 }))] {
        println!("{} {:?}", s.size(), s.grown());
    }
}
