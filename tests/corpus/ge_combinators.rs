use std::fmt::Debug;

type ParseResult<'a, T> = Option<(T, &'a str)>;

fn literal<'a>(word: &'static str) -> impl Fn(&'a str) -> ParseResult<'a, &'static str> {
    move |input| input.strip_prefix(word).map(|rest| (word, rest))
}

fn take_while1<'a>(pred: impl Fn(char) -> bool) -> impl Fn(&'a str) -> ParseResult<'a, &'a str> {
    move |input| {
        let end = input.find(|c| !pred(c)).unwrap_or(input.len());
        (end > 0).then(|| input.split_at(end))
    }
}

fn map<'a, A, B>(p: impl Fn(&'a str) -> ParseResult<'a, A>, f: impl Fn(A) -> B) -> impl Fn(&'a str) -> ParseResult<'a, B> {
    move |input| p(input).map(|(a, rest)| (f(a), rest))
}

fn pair<'a, A, B>(
    first: impl Fn(&'a str) -> ParseResult<'a, A>,
    second: impl Fn(&'a str) -> ParseResult<'a, B>,
) -> impl Fn(&'a str) -> ParseResult<'a, (A, B)> {
    move |input| {
        let (a, rest) = first(input)?;
        let (b, rest) = second(rest)?;
        Some(((a, b), rest))
    }
}

fn either<'a, T>(
    left: impl Fn(&'a str) -> ParseResult<'a, T>,
    right: impl Fn(&'a str) -> ParseResult<'a, T>,
) -> impl Fn(&'a str) -> ParseResult<'a, T> {
    move |input| left(input).or_else(|| right(input))
}

fn many<'a, T>(p: impl Fn(&'a str) -> ParseResult<'a, T>) -> impl Fn(&'a str) -> ParseResult<'a, Vec<T>> {
    move |mut input| {
        let mut out = Vec::new();
        while let Some((item, rest)) = p(input) {
            out.push(item);
            input = rest;
        }
        Some((out, input))
    }
}

fn spaced<'a, T>(p: impl Fn(&'a str) -> ParseResult<'a, T>) -> impl Fn(&'a str) -> ParseResult<'a, T> {
    move |input| p(input.trim_start()).map(|(t, rest)| (t, rest.trim_start()))
}

fn number(input: &str) -> ParseResult<'_, i64> {
    map(take_while1(|c| c.is_ascii_digit()), |s: &str| s.parse().unwrap())(input)
}

#[derive(Debug, Clone, PartialEq)]
enum Expr {
    Num(i64),
    Neg(Box<Expr>),
    Bin(Box<Expr>, char, Box<Expr>),
}

fn factor(input: &str) -> ParseResult<'_, Expr> {
    let input = input.trim_start();
    if let Some(rest) = input.strip_prefix('(') {
        let (e, rest) = expr(rest)?;
        return Some((e, rest.trim_start().strip_prefix(')')?.trim_start()));
    }
    if let Some(rest) = input.strip_prefix('-') {
        let (e, rest) = factor(rest)?;
        return Some((Expr::Neg(Box::new(e)), rest));
    }
    map(spaced(number), Expr::Num)(input)
}

fn chain<'a>(
    operand: impl Fn(&'a str) -> ParseResult<'a, Expr> + Copy,
    ops: &'static [&'static str],
) -> impl Fn(&'a str) -> ParseResult<'a, Expr> {
    move |input| {
        let (mut left, mut rest) = operand(input)?;
        while let Some((op, after)) = ops.iter().find_map(|o| spaced(literal(o))(rest)) {
            let (right, after) = operand(after)?;
            left = Expr::Bin(Box::new(left), op.chars().next()?, Box::new(right));
            rest = after;
        }
        Some((left, rest))
    }
}

fn term(input: &str) -> ParseResult<'_, Expr> {
    chain(factor, &["*", "/"])(input)
}

fn expr(input: &str) -> ParseResult<'_, Expr> {
    chain(term, &["+", "-"])(input)
}

fn eval(e: &Expr) -> Result<i64, &'static str> {
    Ok(match e {
        Expr::Num(n) => *n,
        Expr::Neg(e) => -eval(e)?,
        Expr::Bin(a, op, b) => {
            let (a, b) = (eval(a)?, eval(b)?);
            match op {
                '+' => a + b,
                '-' => a - b,
                '*' => a * b,
                '/' => a.checked_div(b).ok_or("division by zero")?,
                _ => unreachable!(),
            }
        }
    })
}

fn show<T: Debug>(label: &str, r: ParseResult<'_, T>) {
    match r {
        Some((v, rest)) => println!("{label}: {v:?} rest {rest:?}"),
        None => println!("{label}: no match"),
    }
}

fn main() {
    show("literal", literal("let")("let x"));
    show("literal", literal("let")("var x"));
    let ident = take_while1(|c| c.is_alphanumeric() || c == '_');
    show("ident", ident("foo_1+2"));
    let assign = pair(spaced(literal("let")), pair(spaced(take_while1(char::is_alphabetic)), spaced(literal("="))));
    show("assign", assign("  let total = 5"));
    let yes_no = either(map(literal("yes"), |_| true), map(literal("no"), |_| false));
    show("list", many(spaced(yes_no))("yes no  yes maybe"));
    show("numbers", many(spaced(number))("1 22 333 x"));
    for src in ["1 + 2 * 3", "(1+2)*3 - -4", "8 / (4 - 2 * 2)", "2 *", "7 7"] {
        match expr(src) {
            Some((e, "")) => println!("{src} = {:?}", eval(&e)),
            Some((_, rest)) => println!("{src}: trailing {rest:?}"),
            None => println!("{src}: syntax error"),
        }
    }
    println!("{:?}", expr("1-2").unwrap().0);
}
