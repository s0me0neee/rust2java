use std::ops::Range;
use std::path::Path;

use ariadne::{Color, Config, IndexType, Label, Report, ReportKind};
use ra_ap_ide_db::FileId;

#[derive(Debug, Clone, PartialEq)]
pub struct Diag {
    pub file: FileId,
    pub range: Range<usize>,
    pub msg: String,
    pub label: String,
    // Another place that explains this one.
    pub also: Option<(Range<usize>, String)>,
    pub help: Option<String>,
}

pub struct Source {
    pub file: FileId,
    pub name: String,
    pub text: String,
}

impl Source {
    pub fn new(file: FileId, path: &Path, text: String) -> Source {
        let here = std::env::current_dir().ok();
        let short = here.and_then(|h| path.strip_prefix(h).ok().map(Path::to_path_buf));
        Source {
            file,
            name: short.as_deref().unwrap_or(path).display().to_string(),
            text,
        }
    }
}

// The errors and warnings of one file, in the order of its lines. Returns how many warnings.
pub fn show(sources: &[Source], errors: &[Diag], warnings: &[Diag]) -> usize {
    let mut groups: Vec<(bool, Vec<&Diag>)> = errors.iter().map(|d| (true, vec![d])).collect();
    // The same warning in many places is one report.
    for w in warnings {
        let same = groups
            .iter_mut()
            .find(|(error, g)| !error && g[0].msg == w.msg && g[0].file == w.file);
        match same {
            Some((_, g)) => g.push(w),
            None => groups.push((false, vec![w])),
        }
    }
    groups.sort_by_key(|(_, g)| (g[0].file, g[0].range.start));
    let mut shown = 0;
    for (error, group) in groups {
        eprintln!("{}", render(sources, error, &group));
        shown += usize::from(!error);
    }
    shown
}

fn render(sources: &[Source], error: bool, group: &[&Diag]) -> String {
    const SHOWN: usize = 4;
    let first = group[0];
    let (word, color) = match error {
        true => ("error", Color::Red),
        false => ("warning", Color::Yellow),
    };
    let Some(source) = sources.iter().find(|s| s.file == first.file) else {
        return format!("{word}: {}", first.msg);
    };
    let span = |r: &Range<usize>| (source.name.clone(), one_line(&source.text, r));
    let mut labels = Vec::new();
    for (i, d) in group.iter().take(SHOWN).enumerate() {
        labels.push((&d.range, if i == 0 { d.label.as_str() } else { "" }, color));
        if let Some((range, text)) = &d.also {
            labels.push((range, text, Color::Cyan));
        }
    }
    // Ariadne starts a new excerpt for a label above the one before it.
    labels.sort_by_key(|(r, _, _)| r.start);
    let mut report = Report::build(ReportKind::Custom(word, color), span(&first.range))
        .with_config(Config::new().with_index_type(IndexType::Byte))
        .with_message(&first.msg)
        .with_labels(labels.into_iter().map(|(range, text, color)| {
            let label = Label::new(span(range)).with_color(color);
            match text {
                "" => label,
                _ => label.with_message(text),
            }
        }));
    if group.len() > SHOWN {
        report.add_note(format!("{} more places like this", group.len() - SHOWN));
    }
    if let Some(help) = &first.help {
        report.add_help(help);
    }
    let mut out = Vec::new();
    let text = ariadne::Source::from(source.text.as_str());
    match report.finish().write((source.name.clone(), text), &mut out) {
        Ok(()) => String::from_utf8_lossy(&out).into_owned(),
        Err(_) => format!("{word}: {}: {}", source.name, first.msg),
    }
}

// A whole function or `impl` is shown by its first line.
fn one_line(text: &str, r: &Range<usize>) -> Range<usize> {
    let start = r.start.min(text.len());
    let rest = &text[start..r.end.clamp(start, text.len())];
    let line = rest.split('\n').next().unwrap_or("").trim_end();
    let next = text[start..].chars().next().map_or(0, char::len_utf8);
    start..start + line.len().max(next)
}

pub fn count(n: usize, what: &str) -> String {
    format!("{n} {what}{}", if n == 1 { "" } else { "s" })
}
