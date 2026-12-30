use std::collections::BTreeMap;

#[derive(Debug, Clone)]
pub struct Comment {
    pub text: String,
    // Nothing else is on its line.
    pub alone: bool,
}

// The lines of a Rust item: with its comments, by itself, to its end.
#[derive(Debug, Clone, Copy)]
pub struct Item {
    pub start: u32,
    pub own: u32,
    pub end: u32,
}

#[derive(Debug, Default)]
pub struct Comments {
    pub lines: BTreeMap<u32, Vec<Comment>>,
    // Simple mode: whose comments move along when Java has them in another order.
    pub items: Vec<Item>,
}

// A comment printed away from its line shares one with code until `javafmt` lays it out.
const ALONE: char = '\u{e000}';
const AFTER: char = '\u{e001}';
const END: &str = "*\u{e002}/";
const NEWLINE: &str = "\u{e003}";

impl Comment {
    pub fn inline(&self) -> String {
        let flag = if self.alone { ALONE } else { AFTER };
        let text = self.text.replace("*/", END).replace('\n', NEWLINE);
        format!("/*{flag}{text}*/")
    }

    pub fn parse(java: &str) -> Option<Comment> {
        let body = java.strip_prefix("/*")?.strip_suffix("*/")?;
        let alone = body.starts_with(ALONE);
        let text = body.strip_prefix([ALONE, AFTER])?;
        Some(Comment {
            text: text.replace(END, "*/").replace(NEWLINE, "\n"),
            alone,
        })
    }
}

// For Java that keeps its layout: `/*// text*/`.
pub fn plain(java: &str) -> String {
    java.replace([ALONE, AFTER], "")
        .replace(END, "* /")
        .replace(NEWLINE, "\n")
}

// `/// text` is `// text`: a plain comment, not Javadoc.
pub fn to_java(rust: &str, doc: bool) -> String {
    let mut text = rust.to_string();
    if doc {
        text.remove(2);
    }
    // Rust nests block comments, Java ends at the first `*/`.
    if let Some(body) = text.strip_prefix("/*").and_then(|t| t.strip_suffix("*/")) {
        text = format!("/*{}*/", body.replace("*/", "* /"));
    }
    // Java reads `\u0041` in comments too, and rejects `\user`; `\\u` is no escape.
    let mut out = String::new();
    let mut slashes = 0;
    for c in text.chars() {
        if c == 'u' && slashes % 2 == 1 {
            out.push('\\');
        }
        slashes = if c == '\\' { slashes + 1 } else { 0 };
        out.push(c);
    }
    out
}
