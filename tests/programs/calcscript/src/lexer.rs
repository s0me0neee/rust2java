use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum Token {
    Number(f64),
    Text(String),
    Ident(String),
    Keyword(Keyword),
    Symbol(&'static str),
    Eof,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keyword {
    Let,
    Fn,
    If,
    Else,
    While,
    Return,
    And,
    Or,
    Not,
    True,
    False,
    Nil,
}

impl Keyword {
    fn from_word(word: &str) -> Option<Keyword> {
        use Keyword::*;
        Some(match word {
            "let" => Let,
            "fn" => Fn,
            "if" => If,
            "else" => Else,
            "while" => While,
            "return" => Return,
            "and" => And,
            "or" => Or,
            "not" => Not,
            "true" => True,
            "false" => False,
            "nil" => Nil,
            _ => return None,
        })
    }
}

#[derive(Debug)]
pub struct LexError {
    pub line: usize,
    pub kind: LexErrorKind,
}

#[derive(Debug)]
pub enum LexErrorKind {
    Unexpected(char),
    UnterminatedString,
}

impl fmt::Display for LexError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: ", self.line)?;
        match self.kind {
            LexErrorKind::Unexpected(c) => write!(f, "unexpected {c:?}"),
            LexErrorKind::UnterminatedString => write!(f, "unterminated string"),
        }
    }
}

const SYMBOLS: [&str; 17] = ["==", "+", "-", "*", "/", "%", "<", "=", "(", ")", "{", "}", "[", "]", ",", ";", "!"];

pub fn tokenize(source: &str) -> Result<Vec<Token>, LexError> {
    let mut tokens = Vec::new();
    let mut line = 1;
    let mut chars = source.char_indices().peekable();
    'outer: while let Some((start, c)) = chars.next() {
        match c {
            '\n' => line += 1,
            c if c.is_whitespace() => {}
            '"' => {
                let mut text = String::new();
                loop {
                    match chars.next() {
                        Some((_, '"')) => break,
                        Some((_, ch)) => text.push(ch),
                        None => return Err(LexError { line, kind: LexErrorKind::UnterminatedString }),
                    }
                }
                tokens.push(Token::Text(text));
            }
            '0'..='9' => {
                let mut end = start + 1;
                while let Some(&(i, d)) = chars.peek() {
                    if !d.is_ascii_digit() && d != '.' {
                        break;
                    }
                    end = i + d.len_utf8();
                    chars.next();
                }
                tokens.push(Token::Number(source[start..end].parse().unwrap()));
            }
            c if c.is_alphabetic() || c == '_' => {
                let mut end = start + c.len_utf8();
                while let Some((i, d)) = chars.next_if(|(_, d)| d.is_alphanumeric() || *d == '_') {
                    end = i + d.len_utf8();
                }
                let word = &source[start..end];
                tokens.push(Keyword::from_word(word).map_or_else(|| Token::Ident(word.to_string()), Token::Keyword));
            }
            _ => {
                for s in SYMBOLS {
                    if source[start..].starts_with(s) {
                        for _ in 1..s.len() {
                            chars.next();
                        }
                        tokens.push(Token::Symbol(s));
                        continue 'outer;
                    }
                }
                return Err(LexError { line, kind: LexErrorKind::Unexpected(c) });
            }
        }
    }
    tokens.push(Token::Eof);
    Ok(tokens)
}
