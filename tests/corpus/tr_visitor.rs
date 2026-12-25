use std::collections::HashMap;
use std::rc::Rc;

#[derive(Debug, Clone)]
enum Expr {
    Num(f64),
    Var(Rc<str>),
    Unary { op: UnOp, expr: Box<Expr> },
    Binary { op: BinOp, lhs: Box<Expr>, rhs: Box<Expr> },
    Let { name: Rc<str>, value: Box<Expr>, body: Box<Expr> },
    Call(String, Vec<Expr>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Pow,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum UnOp {
    Neg,
    Sqrt,
}

impl BinOp {
    fn symbol(self) -> char {
        match self {
            BinOp::Add => '+',
            BinOp::Sub => '-',
            BinOp::Mul => '*',
            BinOp::Div => '/',
            BinOp::Pow => '^',
        }
    }
    fn precedence(self) -> u8 {
        match self {
            BinOp::Add | BinOp::Sub => 1,
            BinOp::Mul | BinOp::Div => 2,
            BinOp::Pow => 3,
        }
    }
    fn apply(self, a: f64, b: f64) -> f64 {
        match self {
            Self::Add => a + b,
            Self::Sub => a - b,
            Self::Mul => a * b,
            Self::Div => a / b,
            Self::Pow => a.powf(b),
        }
    }
}

trait Visitor {
    type Output;

    fn visit_num(&mut self, n: f64) -> Self::Output;
    fn visit_var(&mut self, name: &str) -> Self::Output;
    fn visit_unary(&mut self, op: UnOp, expr: &Expr) -> Self::Output;
    fn visit_binary(&mut self, op: BinOp, lhs: &Expr, rhs: &Expr) -> Self::Output;
    fn visit_let(&mut self, name: &Rc<str>, value: &Expr, body: &Expr) -> Self::Output;
    fn visit_call(&mut self, name: &str, args: &[Expr]) -> Self::Output;

    fn visit(&mut self, expr: &Expr) -> Self::Output {
        match expr {
            Expr::Num(n) => self.visit_num(*n),
            Expr::Var(name) => self.visit_var(name),
            Expr::Unary { op, expr } => self.visit_unary(*op, expr),
            Expr::Binary { op, lhs, rhs } => self.visit_binary(*op, lhs, rhs),
            Expr::Let { name, value, body } => self.visit_let(name, value, body),
            Expr::Call(name, args) => self.visit_call(name, args),
        }
    }
}

struct Printer {
    parent: u8,
}

impl Printer {
    fn with<R>(&mut self, precedence: u8, f: impl FnOnce(&mut Self) -> R) -> R {
        let saved = std::mem::replace(&mut self.parent, precedence);
        let r = f(self);
        self.parent = saved;
        r
    }
}

impl Visitor for Printer {
    type Output = String;

    fn visit_num(&mut self, n: f64) -> String {
        n.to_string()
    }
    fn visit_var(&mut self, name: &str) -> String {
        name.to_owned()
    }
    fn visit_unary(&mut self, op: UnOp, expr: &Expr) -> String {
        match op {
            UnOp::Neg => format!("-{}", self.with(4, |p| p.visit(expr))),
            UnOp::Sqrt => format!("sqrt({})", self.with(0, |p| p.visit(expr))),
        }
    }
    fn visit_binary(&mut self, op: BinOp, lhs: &Expr, rhs: &Expr) -> String {
        let p = op.precedence();
        let l = self.with(p, |v| v.visit(lhs));
        let r = self.with(p + 1, |v| v.visit(rhs));
        let text = format!("{l} {} {r}", op.symbol());
        if p < self.parent { format!("({text})") } else { text }
    }
    fn visit_let(&mut self, name: &Rc<str>, value: &Expr, body: &Expr) -> String {
        format!("let {name} = {} in {}", self.with(0, |p| p.visit(value)), self.with(0, |p| p.visit(body)))
    }
    fn visit_call(&mut self, name: &str, args: &[Expr]) -> String {
        let args: Vec<String> = args.iter().map(|a| self.with(0, |p| p.visit(a))).collect();
        format!("{name}({})", args.join(", "))
    }
}

type Builtin = fn(&[f64]) -> Option<f64>;

struct Evaluator {
    scopes: Vec<(Rc<str>, f64)>,
    builtins: HashMap<&'static str, Builtin>,
}

impl Evaluator {
    fn new() -> Self {
        let mut builtins: HashMap<&'static str, Builtin> = HashMap::new();
        builtins.insert("max", |args| args.iter().copied().reduce(f64::max));
        builtins.insert("avg", |args| if args.is_empty() { None } else { Some(args.iter().sum::<f64>() / args.len() as f64) });
        builtins.insert("hyp", |args| match args {
            [a, b] => Some(a.hypot(*b)),
            _ => None,
        });
        Evaluator { scopes: Vec::new(), builtins }
    }
}

impl Visitor for Evaluator {
    type Output = Result<f64, String>;

    fn visit_num(&mut self, n: f64) -> Self::Output {
        Ok(n)
    }
    fn visit_var(&mut self, name: &str) -> Self::Output {
        self.scopes.iter().rfind(|(n, _)| &**n == name).map(|&(_, v)| v).ok_or_else(|| format!("unbound {name}"))
    }
    fn visit_unary(&mut self, op: UnOp, expr: &Expr) -> Self::Output {
        let v = self.visit(expr)?;
        match op {
            UnOp::Neg => Ok(-v),
            UnOp::Sqrt if v < 0.0 => Err(format!("sqrt of {v}")),
            UnOp::Sqrt => Ok(v.sqrt()),
        }
    }
    fn visit_binary(&mut self, op: BinOp, lhs: &Expr, rhs: &Expr) -> Self::Output {
        Ok(op.apply(self.visit(lhs)?, self.visit(rhs)?))
    }
    fn visit_let(&mut self, name: &Rc<str>, value: &Expr, body: &Expr) -> Self::Output {
        let v = self.visit(value)?;
        self.scopes.push((Rc::clone(name), v));
        let result = self.visit(body);
        self.scopes.pop();
        result
    }
    fn visit_call(&mut self, name: &str, args: &[Expr]) -> Self::Output {
        let values = args.iter().map(|a| self.visit(a)).collect::<Result<Vec<_>, _>>()?;
        let f = self.builtins.get(name).ok_or(format!("no function {name}"))?;
        f(&values).ok_or_else(|| format!("{name}: bad arguments {values:?}"))
    }
}

#[derive(Default)]
struct Counter {
    ops: HashMap<BinOp, usize>,
    depth: usize,
    deepest: usize,
}

impl Visitor for Counter {
    type Output = ();
    fn visit_num(&mut self, _: f64) {}
    fn visit_var(&mut self, _: &str) {}
    fn visit_unary(&mut self, _: UnOp, expr: &Expr) {
        self.visit(expr)
    }
    fn visit_binary(&mut self, op: BinOp, lhs: &Expr, rhs: &Expr) {
        *self.ops.entry(op).or_default() += 1;
        self.depth += 1;
        self.deepest = self.deepest.max(self.depth);
        self.visit(lhs);
        self.visit(rhs);
        self.depth -= 1;
    }
    fn visit_let(&mut self, _: &Rc<str>, value: &Expr, body: &Expr) {
        self.visit(value);
        self.visit(body);
    }
    fn visit_call(&mut self, _: &str, args: &[Expr]) {
        for a in args {
            self.visit(a);
        }
    }
}

fn num(n: f64) -> Box<Expr> {
    Box::new(Expr::Num(n))
}
fn var(name: &str) -> Box<Expr> {
    Box::new(Expr::Var(name.into()))
}
fn bin(op: BinOp, lhs: Box<Expr>, rhs: Box<Expr>) -> Box<Expr> {
    Box::new(Expr::Binary { op, lhs, rhs })
}

fn main() {
    use BinOp::*;
    let square = bin(Pow, var("x"), num(2.0));
    let tests: Vec<Expr> = vec![
        *bin(Mul, bin(Add, num(1.0), num(2.5)), num(4.0)),
        *bin(Sub, num(10.0), bin(Sub, num(4.0), num(3.0))),
        Expr::Let { name: "x".into(), value: num(3.0), body: bin(Add, square.clone(), Box::new(Expr::Unary { op: UnOp::Neg, expr: var("x") })) },
        Expr::Unary { op: UnOp::Sqrt, expr: bin(Sub, num(1.0), num(5.0)) },
        Expr::Call("hyp".to_string(), vec![*num(3.0), *num(4.0)]),
        Expr::Call("avg".to_string(), vec![]),
        Expr::Call("max".into(), vec![*num(3.0), *square.clone()]),
        Expr::Call("nope".into(), vec![]),
        *bin(Div, num(1.0), num(8.0)),
    ];
    let mut counter = Counter::default();
    for e in &tests {
        let shown = Printer { parent: 0 }.visit(e);
        match Evaluator::new().visit(e) {
            Ok(v) => println!("{shown} = {v}"),
            Err(why) => println!("{shown} ! {why}"),
        }
        counter.visit(e);
    }
    println!("adds {} pows {} deepest {}", counter.ops[&Add], counter.ops[&Pow], counter.deepest);
}
