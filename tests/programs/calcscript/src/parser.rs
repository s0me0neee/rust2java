use crate::ast::{Expr, Function, Op, Stmt};
use crate::lexer::{Keyword, Token};
use std::rc::Rc;

type Parse<T> = Result<T, String>;

pub struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    pub fn new(tokens: Vec<Token>) -> Self {
        Parser { tokens, pos: 0 }
    }

    fn peek(&self) -> &Token {
        &self.tokens[self.pos]
    }

    fn advance(&mut self) -> Token {
        let t = self.tokens[self.pos].clone();
        if self.pos + 1 < self.tokens.len() {
            self.pos += 1;
        }
        t
    }

    fn eat(&mut self, symbol: &str) -> bool {
        if matches!(self.peek(), Token::Symbol(s) if *s == symbol) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn eat_word(&mut self, word: Keyword) -> bool {
        let hit = *self.peek() == Token::Keyword(word);
        if hit {
            self.advance();
        }
        hit
    }

    fn expect(&mut self, symbol: &str) -> Parse<()> {
        if self.eat(symbol) { Ok(()) } else { Err(format!("expected {symbol:?}, found {:?}", self.peek())) }
    }

    fn ident(&mut self) -> Parse<String> {
        match self.advance() {
            Token::Ident(name) => Ok(name),
            other => Err(format!("expected a name, found {other:?}")),
        }
    }

    pub fn program(&mut self) -> Parse<Vec<Stmt>> {
        let mut out = vec![];
        while *self.peek() != Token::Eof {
            out.push(self.statement()?);
        }
        Ok(out)
    }

    fn block(&mut self) -> Parse<Vec<Stmt>> {
        self.expect("{")?;
        let mut body = Vec::new();
        while !self.eat("}") {
            if *self.peek() == Token::Eof {
                return Err("unclosed block".into());
            }
            body.push(self.statement()?);
        }
        Ok(body)
    }

    fn statement(&mut self) -> Parse<Stmt> {
        if let Token::Keyword(word) = self.peek().clone() {
            match word {
                Keyword::Let => {
                    self.advance();
                    let name = self.ident()?;
                    self.expect("=")?;
                    let value = self.expr(0)?;
                    self.expect(";")?;
                    return Ok(Stmt::Let(name, value));
                }
                Keyword::If => {
                    self.advance();
                    let cond = self.expr(0)?;
                    let then = self.block()?;
                    let otherwise = if self.eat_word(Keyword::Else) { Some(self.block()?) } else { None };
                    return Ok(Stmt::If { cond, then, otherwise });
                }
                Keyword::While => {
                    self.advance();
                    return Ok(Stmt::While(self.expr(0)?, self.block()?));
                }
                Keyword::Fn => {
                    self.advance();
                    let name = self.ident()?;
                    self.expect("(")?;
                    let params = self.comma_list(")", Self::ident)?;
                    let body = self.block()?;
                    return Ok(Stmt::Function(Rc::new(Function { name, params, body })));
                }
                Keyword::Return => {
                    self.advance();
                    let value = if self.eat(";") {
                        None
                    } else {
                        let e = self.expr(0)?;
                        self.expect(";")?;
                        Some(e)
                    };
                    return Ok(Stmt::Return(value));
                }
                _ => {}
            }
        }
        let e = self.expr(0)?;
        let stmt = if self.eat("=") { Stmt::Assign { target: e, value: self.expr(0)? } } else { Stmt::Expr(e) };
        self.expect(";")?;
        Ok(stmt)
    }

    fn comma_list<T>(&mut self, close: &str, item: fn(&mut Self) -> Parse<T>) -> Parse<Vec<T>> {
        let mut items = vec![];
        if self.eat(close) {
            return Ok(items);
        }
        loop {
            items.push(item(self)?);
            if self.eat(close) {
                break Ok(items);
            }
            self.expect(",")?;
        }
    }

    fn infix(&self) -> Option<(u8, Op)> {
        Some(match self.peek() {
            Token::Keyword(Keyword::Or) => (1, Op::Or),
            Token::Keyword(Keyword::And) => (2, Op::And),
            Token::Symbol("==") => (3, Op::Equal),
            Token::Symbol("<") => (4, Op::Less),
            Token::Symbol("+") => (5, Op::Add),
            Token::Symbol("-") => (5, Op::Sub),
            Token::Symbol("*") => (6, Op::Mul),
            Token::Symbol("/") => (6, Op::Div),
            Token::Symbol("%") => (6, Op::Rem),
            _ => return None,
        })
    }

    fn expr(&mut self, min: u8) -> Parse<Expr> {
        let mut left = self.unary()?;
        while let Some((power, op)) = self.infix().filter(|(p, _)| *p > min) {
            self.advance();
            let right = self.expr(power)?;
            left = Expr::Binary(op, Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn unary(&mut self) -> Parse<Expr> {
        if self.eat("-") {
            return Ok(Expr::Negate(Box::new(self.unary()?)));
        }
        if self.eat_word(Keyword::Not) {
            return self.unary().map(|e| Expr::Not(Box::new(e)));
        }
        let mut e = self.primary()?;
        loop {
            if self.eat("(") {
                let args = self.comma_list(")", |p| p.expr(0))?;
                e = Expr::Call { callee: Box::new(e), args };
            } else if self.eat("[") {
                let index = self.expr(0)?;
                self.expect("]")?;
                e = Expr::Index(Box::new(e), Box::new(index));
            } else {
                return Ok(e);
            }
        }
    }

    fn primary(&mut self) -> Parse<Expr> {
        Ok(match self.advance() {
            Token::Number(n) => Expr::Number(n),
            Token::Text(s) => Expr::Text(s.into()),
            Token::Ident(name) => Expr::Name(name),
            Token::Keyword(Keyword::True) => Expr::Bool(true),
            Token::Keyword(Keyword::False) => Expr::Bool(false),
            Token::Keyword(Keyword::Nil) => Expr::Nil,
            Token::Symbol("(") => {
                let inner = self.expr(0)?;
                self.expect(")")?;
                inner
            }
            Token::Symbol("[") => Expr::List(self.comma_list("]", |p| p.expr(0))?),
            other => return Err(format!("unexpected {other:?}")),
        })
    }
}
