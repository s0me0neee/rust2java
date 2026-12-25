use std::iter::Peekable;
use std::str::Chars;

struct Lexer<'a> {
    chars: Peekable<Chars<'a>>,
}

impl<'a> Lexer<'a> {
    fn number(&mut self) -> Option<u32> {
        let mut n = self.chars.next_if(|c| c.is_ascii_digit())?.to_digit(10)?;
        while let Some(c) = self.chars.next_if(char::is_ascii_digit) {
            n = n * 10 + c.to_digit(10).unwrap();
        }
        Some(n)
    }

    fn sum(&mut self) -> Option<u32> {
        let mut total = self.number()?;
        loop {
            if self.chars.next_if_eq(&'+').is_some() {
                total += self.number()?;
            } else if self.chars.next_if_eq(&'-').is_some() {
                total -= self.number()?;
            } else {
                return Some(total);
            }
        }
    }
}

struct Steps {
    left: Peekable<std::vec::IntoIter<i64>>,
}

fn main() {
    for text in ["12+30-2", "7", "x", "1+", "5*3"] {
        let mut lexer = Lexer { chars: text.chars().peekable() };
        println!("{:?} then {:?}", lexer.sum(), lexer.chars.next());
    }
    let mut steps = Steps { left: vec![1, 1, 2, 3].into_iter().peekable() };
    let mut ones = 0;
    while steps.left.next_if_eq(&1).is_some() {
        ones += 1;
    }
    println!("{ones} {:?} {:?}", steps.left.next_if(|n| *n > 2), steps.left.peek());
}
