#[derive(Clone, Copy, Debug, PartialEq)]
enum Align {
    Left,
    Right,
    Center,
    Justify,
}

struct Options {
    width: usize,
    align: Align,
    indent: usize,
}

impl Default for Options {
    fn default() -> Self {
        Self { width: 30, align: Align::Left, indent: 0 }
    }
}

fn wrap<'t>(text: &'t str, width: usize) -> Vec<Vec<&'t str>> {
    let mut lines: Vec<Vec<&str>> = vec![vec![]];
    let mut used = 0;
    for word in text.split_whitespace() {
        let len = word.chars().count();
        let line = lines.last_mut().unwrap();
        if !line.is_empty() && used + 1 + len > width {
            lines.push(vec![word]);
            used = len;
        } else {
            used += len + if line.is_empty() { 0 } else { 1 };
            line.push(word);
        }
    }
    lines
}

fn justify(words: &[&str], width: usize) -> String {
    if words.len() < 2 {
        return words.concat();
    }
    let letters: usize = words.iter().map(|w| w.len()).sum();
    let gaps = words.len() - 1;
    let spaces = width - letters;
    let (each, extra) = (spaces / gaps, spaces % gaps);
    words
        .iter()
        .enumerate()
        .map(|(i, w)| match i {
            i if i == gaps => w.to_string(),
            i => format!("{w}{}", " ".repeat(each + usize::from(i < extra))),
        })
        .collect()
}

fn format_paragraph(text: &str, opts: &Options) -> String {
    let inner = opts.width - opts.indent;
    let lines = wrap(text, inner);
    let last = lines.len() - 1;
    let mut out = String::with_capacity(text.len());
    for (i, words) in lines.iter().enumerate() {
        let plain = words.join(" ");
        let body = match opts.align {
            Align::Left => plain,
            Align::Right => format!("{plain:>inner$}"),
            Align::Center => format!("{plain:^inner$}").trim_end().to_string(),
            Align::Justify if i == last => plain,
            Align::Justify => justify(words, inner),
        };
        out += &" ".repeat(opts.indent);
        out += &body;
        out.push('\n');
    }
    out
}

fn columns(left: &str, right: &str, gap: &str) -> String {
    let l: Vec<&str> = left.lines().collect();
    let r: Vec<&str> = right.lines().collect();
    let w = l.iter().map(|s| s.len()).max().unwrap_or_default();
    (0..l.len().max(r.len()))
        .map(|i| {
            let a = l.get(i).unwrap_or(&"");
            let b = r.get(i).copied().unwrap_or("");
            format!("{a:<w$}{gap}{b}").trim_end().to_owned()
        })
        .collect::<Vec<String>>()
        .join("\n")
}

fn main() {
    let text = "The quick brown fox jumps over the lazy dog while the slow green turtle   quietly watches from under a broad leaf.";
    for align in [Align::Left, Align::Right, Align::Center, Align::Justify] {
        println!("-- {align:?}");
        for line in format_paragraph(text, &Options { align, ..Default::default() }).lines() {
            println!("|{line}|");
        }
    }
    let narrow = Options { width: 16, indent: 2, align: Align::Left };
    let a = format_paragraph("alpha beta gamma delta epsilon", &narrow);
    let b = format_paragraph("one two three four five six seven eight nine ten", &Options { width: 14, ..narrow });
    println!("{}", columns(&a, &b, " | "));
    println!("{:?}", wrap("supercalifragilistic is long", 8));
    println!("{:?}", wrap("", 8));
}
