#[derive(Debug, Clone, PartialEq)]
pub enum Token {
    Word(String),
    Number(i64),
    Text(String),
    Symbol(char),
}

pub fn lex(src: &str) -> Result<Vec<Token>, (usize, char)> {
    let mut tokens = Vec::new();
    let mut chars = src.char_indices().peekable();
    while let Some(&(i, c)) = chars.peek() {
        if c.is_whitespace() {
            chars.next();
        } else if c.is_alphabetic() || c == '_' {
            let mut end = i;
            while let Some((j, c)) = chars.next_if(|(_, c)| c.is_alphanumeric() || *c == '_') {
                end = j + c.len_utf8();
            }
            tokens.push(Token::Word(src[i..end].to_string()));
        } else if c.is_ascii_digit() || c == '-' {
            chars.next();
            let mut text = c.to_string();
            while let Some((_, d)) = chars.next_if(|p| p.1.is_ascii_digit()) {
                text.push(d);
            }
            tokens.push(Token::Number(text.parse().map_err(|_| (tokens.len() + 1, c))?));
        } else if c == '\'' {
            chars.next();
            let text: String = chars.by_ref().map(|(_, c)| c).take_while(|&c| c != '\'').collect();
            tokens.push(Token::Text(text));
        } else if "(),=<>!*".contains(c) {
            chars.next();
            tokens.push(Token::Symbol(c));
        } else {
            return Err((tokens.len() + 1, c));
        }
    }
    Ok(tokens)
}
