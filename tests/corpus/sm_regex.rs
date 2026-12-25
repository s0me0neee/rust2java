//! Tiny regex engine: parser to AST, compiler to instructions, Pike-style VM.
use std::iter::Peekable;
use std::str::Chars;

#[derive(Debug, Clone, PartialEq)]
enum Ast {
    Empty,
    Char(char),
    Any,
    Class { negated: bool, ranges: Vec<(char, char)> },
    Concat(Vec<Ast>),
    Alt(Box<Ast>, Box<Ast>),
    Repeat { node: Box<Ast>, min: u32, max: Option<u32> },
    Start,
    End,
}

struct Parser<'a> {
    chars: Peekable<Chars<'a>>,
}

impl<'a> Parser<'a> {
    fn new(pattern: &'a str) -> Self {
        Parser { chars: pattern.chars().peekable() }
    }

    fn alternation(&mut self) -> Result<Ast, String> {
        let left = self.concat()?;
        if self.chars.next_if_eq(&'|').is_some() {
            let right = self.alternation()?;
            return Ok(Ast::Alt(Box::new(left), Box::new(right)));
        }
        Ok(left)
    }

    fn concat(&mut self) -> Result<Ast, String> {
        let mut items = vec![];
        while let Some(&c) = self.chars.peek() {
            if c == '|' || c == ')' {
                break;
            }
            let atom = self.atom()?;
            items.push(self.postfix(atom));
        }
        Ok(match items.len() {
            0 => Ast::Empty,
            1 => items.pop().unwrap(),
            _ => Ast::Concat(items),
        })
    }

    fn postfix(&mut self, mut node: Ast) -> Ast {
        while let Some(op) = self.chars.next_if(|c| matches!(c, '*' | '+' | '?')) {
            let (min, max) = match op {
                '*' => (0, None),
                '+' => (1, None),
                '?' => (0, Some(1)),
                _ => unreachable!(),
            };
            node = Ast::Repeat { node: Box::new(node), min, max };
        }
        node
    }

    fn atom(&mut self) -> Result<Ast, String> {
        match self.chars.next().ok_or("unexpected end")? {
            '(' => {
                let inner = self.alternation()?;
                match self.chars.next() {
                    Some(')') => Ok(inner),
                    _ => Err("missing )".to_string()),
                }
            }
            '[' => self.class(),
            '.' => Ok(Ast::Any),
            '^' => Ok(Ast::Start),
            '$' => Ok(Ast::End),
            '\\' => match self.chars.next() {
                Some('d') => Ok(Ast::Class { negated: false, ranges: vec![('0', '9')] }),
                Some('w') => Ok(Ast::Class { negated: false, ranges: vec![('a', 'z'), ('A', 'Z'), ('0', '9'), ('_', '_')] }),
                Some(c) => Ok(Ast::Char(c)),
                None => Err("trailing backslash".to_string()),
            },
            c @ ('*' | '+' | '?') => Err(format!("nothing to repeat before {c}")),
            c => Ok(Ast::Char(c)),
        }
    }

    fn class(&mut self) -> Result<Ast, String> {
        let negated = self.chars.next_if_eq(&'^').is_some();
        let mut ranges = Vec::new();
        loop {
            let lo = self.chars.next().ok_or("unclosed class")?;
            if lo == ']' {
                break;
            }
            if self.chars.peek() == Some(&'-') {
                self.chars.next();
                let hi = self.chars.next().ok_or("unclosed range")?;
                if hi < lo {
                    return Err(format!("bad range {lo}-{hi}"));
                }
                ranges.push((lo, hi));
            } else {
                ranges.push((lo, lo));
            }
        }
        Ok(Ast::Class { negated, ranges })
    }
}

#[derive(Debug, Clone)]
enum Inst {
    Char(char),
    Any,
    Class(bool, Vec<(char, char)>),
    Split(usize, usize),
    Jump(usize),
    AssertStart,
    AssertEnd,
    Match,
}

#[derive(Default)]
struct Program {
    code: Vec<Inst>,
}

impl Program {
    fn emit(&mut self, inst: Inst) -> usize {
        self.code.push(inst);
        self.code.len() - 1
    }

    fn compile(&mut self, ast: &Ast) {
        match ast {
            Ast::Empty => {}
            Ast::Char(c) => {
                self.emit(Inst::Char(*c));
            }
            Ast::Any => {
                self.emit(Inst::Any);
            }
            Ast::Class { negated, ranges } => {
                self.emit(Inst::Class(*negated, ranges.clone()));
            }
            Ast::Start => drop(self.emit(Inst::AssertStart)),
            Ast::End => drop(self.emit(Inst::AssertEnd)),
            Ast::Concat(items) => items.iter().for_each(|i| self.compile(i)),
            Ast::Alt(a, b) => {
                let split = self.emit(Inst::Split(0, 0));
                self.compile(a);
                let jump = self.emit(Inst::Jump(0));
                let right = self.code.len();
                self.compile(b);
                self.code[split] = Inst::Split(split + 1, right);
                self.code[jump] = Inst::Jump(self.code.len());
            }
            Ast::Repeat { node, min, max } => {
                for _ in 0..*min {
                    self.compile(node);
                }
                let split = self.emit(Inst::Split(0, 0));
                self.compile(node);
                if max.is_none() {
                    self.emit(Inst::Jump(split));
                }
                let end = self.code.len();
                if let Inst::Split(a, b) = &mut self.code[split] {
                    *a = split + 1;
                    *b = end;
                }
            }
        }
    }

    fn add_thread(&self, list: &mut Vec<usize>, seen: &mut [bool], pc: usize, at: usize, len: usize) {
        if std::mem::replace(&mut seen[pc], true) {
            return;
        }
        match self.code[pc] {
            Inst::Jump(to) => self.add_thread(list, seen, to, at, len),
            Inst::Split(a, b) => {
                self.add_thread(list, seen, a, at, len);
                self.add_thread(list, seen, b, at, len);
            }
            Inst::AssertStart if at == 0 => self.add_thread(list, seen, pc + 1, at, len),
            Inst::AssertEnd if at == len => self.add_thread(list, seen, pc + 1, at, len),
            Inst::AssertStart | Inst::AssertEnd => {}
            _ => list.push(pc),
        }
    }

    fn match_at(&self, text: &[char], start: usize) -> Option<usize> {
        let mut current = vec![];
        self.add_thread(&mut current, &mut vec![false; self.code.len()], 0, start, text.len());
        let mut found = None;
        for at in start..=text.len() {
            let mut next = Vec::new();
            let mut seen = vec![false; self.code.len()];
            for &pc in &current {
                let step = match &self.code[pc] {
                    Inst::Match => {
                        found = Some(at);
                        break;
                    }
                    Inst::Char(c) => text.get(at) == Some(c),
                    Inst::Any => at < text.len(),
                    Inst::Class(neg, ranges) => text.get(at).is_some_and(|c| ranges.iter().any(|(lo, hi)| (lo..=hi).contains(&c)) != *neg),
                    _ => unreachable!("control instruction in thread list"),
                };
                if step {
                    self.add_thread(&mut next, &mut seen, pc + 1, at + 1, text.len());
                }
            }
            if next.is_empty() {
                break;
            }
            current = next;
        }
        found
    }
}

struct Regex {
    program: Program,
}

impl Regex {
    fn new(pattern: &str) -> Result<Regex, String> {
        let mut parser = Parser::new(pattern);
        let ast = parser.alternation()?;
        if let Some(c) = parser.chars.next() {
            return Err(format!("unexpected {c}"));
        }
        let mut program = Program::default();
        program.compile(&ast);
        program.emit(Inst::Match);
        Ok(Regex { program })
    }

    fn find(&self, text: &str) -> Option<(usize, String)> {
        let chars: Vec<char> = text.chars().collect();
        (0..=chars.len()).find_map(|s| self.program.match_at(&chars, s).map(|e| (s, chars[s..e].iter().collect())))
    }

    fn find_all(&self, text: &str) -> Vec<String> {
        let chars: Vec<char> = text.chars().collect();
        let mut out = vec![];
        let mut at = 0;
        while at <= chars.len() {
            match self.program.match_at(&chars, at) {
                Some(end) if end > at => {
                    out.push(chars[at..end].iter().collect::<String>());
                    at = end;
                }
                _ => at += 1,
            }
        }
        out
    }
}

fn main() {
    let cases = [
        ("a(b|c)*d", "xxabcbcd!"),
        ("^hello$", "hello"),
        ("^hello$", "hello!"),
        ("[^a-c]+", "abcxyzabc"),
        ("colou?r", "the color"),
        ("\\d+\\.\\d+", "pi is 3.14159 ok"),
        ("x*", "aaa"),
        ("(foo|foobar)", "foobar"),
    ];
    for (pattern, text) in cases {
        let re = Regex::new(pattern).unwrap();
        println!("{pattern:<14} {text:<20} {:?} [{} insts]", re.find(text), re.program.code.len());
    }
    let words = Regex::new("\\w+").unwrap();
    println!("{:?}", words.find_all("let x_1 = foo(42);"));
    for bad in ["(ab", "*a", "[z-a]", "ab)", "[abc", "x\\"] {
        println!("{bad:?}: {}", Regex::new(bad).err().unwrap_or_default());
    }
    println!("{:?}", Parser::new("a|b+").alternation());
    println!("{:?}", words.program.code.first());
}
