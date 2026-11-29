use std::fmt;
use std::iter::Peekable;
use std::str::Chars;

#[derive(Debug, Clone)]
enum Expr {
    Num(f64),
    Neg(Box<Expr>),
    Bin(Box<Expr>, char, Box<Expr>),
}

impl fmt::Display for Expr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Expr::Num(n) => write!(f, "{}", n),
            Expr::Neg(e) => write!(f, "(-{})", e),
            Expr::Bin(a, op, b) => write!(f, "({} {} {})", a, op, b),
        }
    }
}

struct Parser<'a> {
    chars: Peekable<Chars<'a>>,
}

impl<'a> Parser<'a> {
    fn new(s: &'a str) -> Self {
        Parser { chars: s.chars().peekable() }
    }

    fn skip_ws(&mut self) {
        while let Some(c) = self.chars.peek() {
            if c.is_whitespace() {
                self.chars.next();
            } else {
                break;
            }
        }
    }

    fn expr(&mut self) -> Result<Expr, String> {
        let mut lhs = self.term()?;
        loop {
            self.skip_ws();
            match self.chars.peek() {
                Some(&op) if op == '+' || op == '-' => {
                    self.chars.next();
                    let rhs = self.term()?;
                    lhs = Expr::Bin(Box::new(lhs), op, Box::new(rhs));
                }
                _ => return Ok(lhs),
            }
        }
    }

    fn term(&mut self) -> Result<Expr, String> {
        let mut lhs = self.factor()?;
        loop {
            self.skip_ws();
            match self.chars.peek().copied() {
                Some(op @ ('*' | '/')) => {
                    self.chars.next();
                    let rhs = self.factor()?;
                    lhs = Expr::Bin(Box::new(lhs), op, Box::new(rhs));
                }
                _ => return Ok(lhs),
            }
        }
    }

    fn factor(&mut self) -> Result<Expr, String> {
        self.skip_ws();
        match self.chars.peek().copied() {
            Some('-') => {
                self.chars.next();
                Ok(Expr::Neg(Box::new(self.factor()?)))
            }
            Some('(') => {
                self.chars.next();
                let e = self.expr()?;
                self.skip_ws();
                if self.chars.next() != Some(')') {
                    return Err("expected ')'".to_string());
                }
                Ok(e)
            }
            Some(c) if c.is_ascii_digit() || c == '.' => {
                let mut s = String::new();
                while let Some(&d) = self.chars.peek() {
                    if d.is_ascii_digit() || d == '.' {
                        s.push(d);
                        self.chars.next();
                    } else {
                        break;
                    }
                }
                s.parse::<f64>().map(Expr::Num).map_err(|e| format!("bad number {:?}: {}", s, e))
            }
            Some(c) => Err(format!("unexpected {:?}", c)),
            None => Err("unexpected end".into()),
        }
    }
}

fn eval(e: &Expr) -> Result<f64, String> {
    Ok(match e {
        Expr::Num(n) => *n,
        Expr::Neg(e) => -eval(e)?,
        Expr::Bin(a, op, b) => {
            let (x, y) = (eval(a)?, eval(b)?);
            match op {
                '+' => x + y,
                '-' => x - y,
                '*' => x * y,
                '/' if y == 0.0 => return Err("division by zero".into()),
                '/' => x / y,
                _ => unreachable!(),
            }
        }
    })
}

fn run(src: &str) -> Result<(String, f64), String> {
    let mut p = Parser::new(src);
    let e = p.expr()?;
    p.skip_ws();
    if let Some(c) = p.chars.next() {
        return Err(format!("trailing {:?}", c));
    }
    let v = eval(&e)?;
    Ok((e.to_string(), v))
}

fn main() {
    for src in ["1 + 2 * 3", "(1 + 2) * 3", "-4 / (2 - 2)", "2 * (3 + 4) - -1", "1.5.2 + 1", "7 $ 2", "(8 / 4", "10 / 4 * 2"] {
        match run(src) {
            Ok((tree, v)) => println!("{:<18} => {} = {}", src, tree, v),
            Err(e) => println!("{:<18} => error: {}", src, e),
        }
    }
}
