#[derive(Debug, Clone, PartialEq)]
enum Block<'a> {
    Heading(usize, &'a str),
    Paragraph(Vec<&'a str>),
    Bullets(Vec<&'a str>),
    Code { lang: Option<&'a str>, lines: Vec<&'a str> },
    Rule,
}

fn parse(source: &str) -> Vec<Block<'_>> {
    let mut blocks = Vec::new();
    let mut lines = source.lines().peekable();
    while let Some(line) = lines.next() {
        let trimmed = line.trim_end();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(lang) = trimmed.strip_prefix("```") {
            let mut body = vec![];
            while let Some(l) = lines.next() {
                if l.starts_with("```") {
                    break;
                }
                body.push(l);
            }
            blocks.push(Block::Code { lang: Some(lang).filter(|l| !l.is_empty()), lines: body });
        } else if trimmed == "---" {
            blocks.push(Block::Rule);
        } else if trimmed.starts_with('#') {
            let level = trimmed.chars().take_while(|&c| c == '#').count();
            blocks.push(Block::Heading(level.min(6), trimmed[level..].trim_start()));
        } else if let Some(first) = trimmed.strip_prefix("- ") {
            let mut items = vec![first];
            while let Some(next) = lines.peek().and_then(|l| l.strip_prefix("- ")) {
                items.push(next);
                lines.next();
            }
            blocks.push(Block::Bullets(items));
        } else {
            let mut text = vec![trimmed];
            while let Some(next) = lines.next_if(|l| !l.trim().is_empty() && !l.starts_with('#')) {
                text.push(next.trim());
            }
            blocks.push(Block::Paragraph(text));
        }
    }
    blocks
}

fn escape(text: &str, out: &mut String) {
    for c in text.chars() {
        match c {
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '&' => out.push_str("&amp;"),
            other => out.push(other),
        }
    }
}

fn inline(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    let mut bold = false;
    while !rest.is_empty() {
        if let Some(tail) = rest.strip_prefix("**") {
            out += if bold { "</b>" } else { "<b>" };
            bold = !bold;
            rest = tail;
        } else if rest.starts_with('`') {
            match rest[1..].find('`') {
                Some(end) => {
                    out.push_str("<code>");
                    escape(&rest[1..=end], &mut out);
                    out.push_str("</code>");
                    rest = &rest[end + 2..];
                }
                None => {
                    out.push('`');
                    rest = &rest[1..];
                }
            }
        } else if let Some((label, url, tail)) = link(rest) {
            out.push_str(&format!("<a href=\"{url}\">{}</a>", inline(label)));
            rest = tail;
        } else {
            let mut chars = rest.chars();
            let c = chars.next().unwrap();
            escape(&c.to_string(), &mut out);
            rest = chars.as_str();
        }
    }
    if bold {
        out.push_str("</b>");
    }
    out
}

fn link(text: &str) -> Option<(&str, &str, &str)> {
    let body = text.strip_prefix('[')?;
    let (label, after) = body.split_once(']')?;
    let after = after.strip_prefix('(')?;
    let close = after.find(')')?;
    Some((label, &after[..close], &after[close + 1..]))
}

fn render(blocks: &[Block]) -> String {
    let mut html = String::new();
    for block in blocks {
        let piece = match block {
            Block::Heading(n, text) => format!("<h{n}>{}</h{n}>", inline(text)),
            Block::Paragraph(lines) => format!("<p>{}</p>", inline(&lines.join(" "))),
            Block::Bullets(items) => {
                let body: String = items.iter().map(|i| format!("<li>{}</li>", inline(i))).collect();
                format!("<ul>{body}</ul>")
            }
            Block::Code { lang, lines } => {
                let mut code = String::new();
                for l in lines {
                    escape(l, &mut code);
                    code.push('\n');
                }
                match lang {
                    Some(l) => format!("<pre class=\"{l}\">{code}</pre>"),
                    None => format!("<pre>{code}</pre>"),
                }
            }
            Block::Rule => "<hr>".to_string(),
        };
        html.push_str(&piece);
        html.push('\n');
    }
    html
}

fn main() {
    let doc = "\
# Release **2.0**

A new version with `a < b` checks,
and [docs](https://example.org/x) for all.

- fast
- **small** & simple
- [nested **label**](u)
## Code
```rust
if a < b { x(); }
```
---
```
plain
```
unclosed ` tick and **bold
";
    let blocks = parse(doc);
    println!("{} blocks", blocks.len());
    print!("{}", render(&blocks));
    let headings: Vec<_> = blocks.iter().filter_map(|b| if let Block::Heading(n, t) = b { Some((*n, *t)) } else { None }).collect();
    println!("{headings:?}");
    println!("{:?}", blocks.last().unwrap());
    println!("{}", blocks.contains(&Block::Rule));
}
