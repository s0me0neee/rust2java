use std::iter::Peekable;
use std::str::Chars;
#[derive(Debug, Clone, PartialEq)]
enum Node { Char(char), Any, Class { neg: bool, ranges: Vec<(char, char)> }, Star(Box<Node>), Plus(Box<Node>), Opt(Box<Node>), Group(Vec<Vec<Node>>), Start, End }
struct Parser<'a> { it: Peekable<Chars<'a>>, depth: usize }
impl<'a> Parser<'a> {
    fn new(s: &'a str) -> Self { Parser { it: s.chars().peekable(), depth: 0 } }
    fn alts(&mut self) -> Result<Vec<Vec<Node>>, String> {
        let mut all = vec![vec![]];
        while let Some(&c) = self.it.peek() {
            match c {
                '|' => { self.it.next(); all.push(Vec::new()); }
                ')' if self.depth > 0 => break,
                ')' => return Err("unmatched )".to_string()),
                _ => { let n = self.item()?; all.last_mut().unwrap().push(n); }
            }
        }
        Ok(all)
    }
    fn item(&mut self) -> Result<Node, String> {
        let base = match self.it.next().unwrap() {
            '.' => Node::Any,
            '^' => Node::Start,
            '$' => Node::End,
            '(' => {
                self.depth += 1;
                let g = self.alts()?;
                self.depth -= 1;
                if self.it.next() != Some(')') { return Err("missing )".into()); }
                Node::Group(g)
            }
            '[' => self.class()?,
            '\\' => match self.it.next() {
                Some('d') => Node::Class { neg: false, ranges: vec![('0', '9')] },
                Some('w') => Node::Class { neg: false, ranges: vec![('a', 'z'), ('A', 'Z'), ('0', '9'), ('_', '_')] },
                Some(c) => Node::Char(c),
                None => return Err("trailing \\".into()),
            },
            c @ ('*' | '+' | '?') => return Err(format!("nothing to repeat before {c}")),
            c => Node::Char(c),
        };
        Ok(match self.it.next_if(|c| "*+?".contains(*c)) {
            Some('*') => Node::Star(Box::new(base)),
            Some('+') => Node::Plus(Box::new(base)),
            Some(_) => Node::Opt(Box::new(base)),
            None => base,
        })
    }
    fn class(&mut self) -> Result<Node, String> {
        let neg = self.it.next_if_eq(&'^').is_some();
        let mut ranges = vec![];
        loop {
            match self.it.next() {
                Some(']') if !ranges.is_empty() => return Ok(Node::Class { neg, ranges }),
                Some(a) => {
                    let b = if self.it.peek() == Some(&'-') { self.it.next(); self.it.next().ok_or("bad class")? } else { a };
                    ranges.push((a, b));
                }
                None => return Err("missing ]".into()),
            }
        }
    }
}
fn run(nodes: &[Node], s: &[char], at: usize, k: &mut dyn FnMut(usize) -> bool) -> bool {
    let Some((first, rest)) = nodes.split_first() else { return k(at) };
    match first {
        Node::Start => at == 0 && run(rest, s, at, k),
        Node::End => at == s.len() && run(rest, s, at, k),
        Node::Star(n) => star(n, rest, s, at, k),
        Node::Plus(n) => { let one = std::slice::from_ref(&**n); run(one, s, at, &mut |i| star(n, rest, s, i, k)) }
        Node::Opt(n) => run(std::slice::from_ref(&**n), s, at, &mut |i| run(rest, s, i, k)) || run(rest, s, at, k),
        Node::Group(alts) => alts.iter().any(|a| run(a, s, at, &mut |i| run(rest, s, i, k))),
        one => s.get(at).is_some_and(|&c| hit(one, c)) && run(rest, s, at + 1, k),
    }
}
fn star(n: &Node, rest: &[Node], s: &[char], at: usize, k: &mut dyn FnMut(usize) -> bool) -> bool {
    let mut ends = vec![at];
    while let Some(&e) = ends.last() {
        let mut next = None;
        run(std::slice::from_ref(n), s, e, &mut |i| { next = Some(i); true });
        match next { Some(i) if i > e => ends.push(i), _ => break }
    }
    ends.into_iter().rev().any(|e| run(rest, s, e, k))
}
fn hit(n: &Node, c: char) -> bool {
    match n { Node::Char(x) => *x == c, Node::Any => c != '\n', Node::Class { neg, ranges } => ranges.iter().any(|&(a, b)| (a..=b).contains(&c)) != *neg, _ => false }
}
fn find(pat: &str, text: &str) -> Result<Option<String>, String> {
    let alts = Parser::new(pat).alts()?;
    let s: Vec<char> = text.chars().collect();
    let root = [Node::Group(alts)];
    for i in 0..=s.len() {
        let mut end = None;
        if run(&root, &s, i, &mut |e| { end = Some(e); true }) { return Ok(Some(s[i..end.unwrap()].iter().collect())); }
    }
    Ok(None)
}
fn main() {
    for (p, t) in [("a+b", "xaaab"), ("^\\d+$", "123"), ("^\\d+$", "12a"), ("(foo|ba[rz])+", "xfoobarbaz!"), ("[^a-c]x?", "abcdx"), ("colou?r", "my color"), ("a(b", "ab"), ("*a", "a"), ("[z", "z"), ("w\\w*", "say what_9 now"), ("a.c", "a\nc abc")] {
        match find(p, t) { Ok(Some(m)) => println!("{p:<14} {t:?} -> {m:?}"), Ok(None) => println!("{p:<14} {t:?} -> no match"), Err(e) => println!("{p:<14} error: {e}") }
    }
}
