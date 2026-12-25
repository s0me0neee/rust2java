#[derive(Debug, Clone, Copy, PartialEq)]
enum Tok<'a> {
    Num(f64),
    Id(&'a str),
    Op(char),
    LP,
    RP,
}
struct Lexer<'a> {
    s: &'a str,
    pos: usize,
}
impl<'a> Lexer<'a> {
    fn new(s: &'a str) -> Self {
        Lexer { s, pos: 0 }
    }
}
impl<'a> Iterator for Lexer<'a> {
    type Item = Result<Tok<'a>, String>;
    fn next(&mut self) -> Option<Self::Item> {
        let b = self.s.as_bytes();
        while self.pos < b.len() && b[self.pos].is_ascii_whitespace() {
            self.pos += 1;
        }
        let st = self.pos;
        let c = *b.get(st)?;
        let r = match c {
            b'0'..=b'9' | b'.' => {
                while self.pos < b.len() && matches!(b[self.pos], b'0'..=b'9' | b'.') {
                    self.pos += 1;
                }
                return Some(
                    self.s[st..self.pos]
                        .parse()
                        .map(Tok::Num)
                        .map_err(|e| format!("{e}")),
                );
            }
            b'a'..=b'z' => {
                while self.pos < b.len() && b[self.pos].is_ascii_alphanumeric() {
                    self.pos += 1;
                }
                return Some(Ok(Tok::Id(&self.s[st..self.pos])));
            }
            b'(' => Tok::LP,
            b')' => Tok::RP,
            b'+' | b'-' | b'*' | b'/' => Tok::Op(c as char),
            _ => {
                self.pos += 1;
                return Some(Err(format!("bad {:?} at {}", c as char, st)));
            }
        };
        self.pos += 1;
        Some(Ok(r))
    }
}
fn main() {
    let t: Result<Vec<_>, _> = Lexer::new("3.5*(x1 + 2)").collect();
    println!("{:?}", t);
    let t: Result<Vec<_>, _> = Lexer::new("1 $ 2").collect();
    println!("{:?}", t);
    for t in Lexer::new("a+1.2.3") {
        match t {
            Ok(Tok::Id(s)) => println!("id {s}"),
            Ok(o) => println!("{:?}", o),
            Err(e) => println!("err {e}"),
        }
    }
}
