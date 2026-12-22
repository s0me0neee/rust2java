#[derive(Debug, PartialEq)]
enum Tok<'a> {
    Ident(&'a str),
    Num(i64),
    Sym(char),
    Str(&'a str),
}

struct Lexer<'a> {
    src: &'a str,
    pos: usize,
}

impl<'a> Lexer<'a> {
    fn new(src: &'a str) -> Self {
        Lexer { src, pos: 0 }
    }
    fn rest(&self) -> &'a str {
        &self.src[self.pos..]
    }
    fn take_while(&mut self, f: impl Fn(char) -> bool) -> &'a str {
        let start = self.pos;
        while let Some(c) = self.rest().chars().next() {
            if !f(c) {
                break;
            }
            self.pos += c.len_utf8();
        }
        &self.src[start..self.pos]
    }
}

impl<'a> Iterator for Lexer<'a> {
    type Item = Tok<'a>;
    fn next(&mut self) -> Option<Tok<'a>> {
        self.take_while(char::is_whitespace);
        let c = self.rest().chars().next()?;
        if c.is_ascii_digit() {
            return Some(Tok::Num(self.take_while(|c| c.is_ascii_digit()).parse().unwrap()));
        }
        if c.is_alphabetic() || c == '_' {
            return Some(Tok::Ident(self.take_while(|c| c.is_alphanumeric() || c == '_')));
        }
        self.pos += 1;
        if c == '"' {
            let s = self.take_while(|c| c != '"');
            self.pos += 1;
            return Some(Tok::Str(s));
        }
        Some(Tok::Sym(c))
    }
}

fn longest_ident<'a>(toks: &[Tok<'a>]) -> Option<&'a str> {
    toks.iter()
        .filter_map(|t| match t {
            Tok::Ident(s) => Some(*s),
            _ => None,
        })
        .max_by_key(|s| s.len())
}

fn main() {
    let src = r#"let total_sum = price * 12 + tax; print("done")"#;
    let toks: Vec<Tok> = Lexer::new(src).collect();
    for t in &toks {
        print!("{:?} ", t);
    }
    println!();
    println!("count {} longest {:?}", toks.len(), longest_ident(&toks));
    let nums: i64 = toks.iter().filter_map(|t| if let Tok::Num(n) = t { Some(*n) } else { None }).sum();
    println!("nums {nums} has_print {}", toks.contains(&Tok::Ident("print")));
    let syms: String = Lexer::new("a+b*(c-d)").filter_map(|t| match t {
        Tok::Sym(c) => Some(c),
        _ => None,
    }).collect();
    println!("syms {syms}");
}
