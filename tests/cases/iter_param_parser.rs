use std::iter::Peekable;
struct Lexer<I: Iterator<Item = char>> {
    it: Peekable<I>,
    line: usize,
}
impl<I: Iterator<Item = char>> Lexer<I> {
    fn new(it: I) -> Self {
        Lexer {
            it: it.peekable(),
            line: 1,
        }
    }
    fn number(&mut self) -> Option<u32> {
        let mut n = None;
        while let Some(d) = self.it.peek().and_then(|c| c.to_digit(10)) {
            n = Some(n.unwrap_or(0) * 10 + d);
            self.it.next();
        }
        n
    }
    fn token(&mut self) -> Option<String> {
        while let Some(c) = self.it.peek() {
            if *c == '\n' {
                self.line += 1;
            }
            if c.is_whitespace() {
                self.it.next();
            } else {
                break;
            }
        }
        if let Some(n) = self.number() {
            return Some(format!("num {n}"));
        }
        self.it.next().map(|c| format!("sym {c}"))
    }
}
fn main() {
    let mut lx = Lexer::new("12 + 3\n* x".chars());
    while let Some(t) = lx.token() {
        println!("{} {}", lx.line, t);
    }
}
