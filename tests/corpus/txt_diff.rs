use std::cmp::max;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Edit<T> {
    Keep(T),
    Insert(T),
    Delete(T),
}

fn lcs_table<T: PartialEq>(a: &[T], b: &[T]) -> Vec<Vec<usize>> {
    let mut table = vec![vec![0; b.len() + 1]; a.len() + 1];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            table[i][j] = if a[i] == b[j] { table[i + 1][j + 1] + 1 } else { max(table[i + 1][j], table[i][j + 1]) };
        }
    }
    table
}

fn diff<'a, T: PartialEq + Copy>(a: &'a [T], b: &'a [T]) -> Vec<Edit<T>> {
    let table = lcs_table(a, b);
    let (mut i, mut j) = (0, 0);
    let mut edits = Vec::new();
    while i < a.len() || j < b.len() {
        if i < a.len() && j < b.len() && a[i] == b[j] {
            edits.push(Edit::Keep(a[i]));
            i += 1;
            j += 1;
        } else if j == b.len() || (i < a.len() && table[i + 1][j] >= table[i][j + 1]) {
            edits.push(Edit::Delete(a[i]));
            i += 1;
        } else {
            edits.push(Edit::Insert(b[j]));
            j += 1;
        }
    }
    edits
}

struct Hunk<'a> {
    old_start: usize,
    new_start: usize,
    lines: Vec<Edit<&'a str>>,
}

impl<'a> Hunk<'a> {
    fn counts(&self) -> (usize, usize) {
        let old = self.lines.iter().filter(|e| !matches!(e, Edit::Insert(_))).count();
        let new = self.lines.iter().filter(|e| !matches!(e, Edit::Delete(_))).count();
        (old, new)
    }
}

fn hunks<'a>(edits: &[Edit<&'a str>], context: usize) -> Vec<Hunk<'a>> {
    let changed: Vec<usize> = edits.iter().enumerate().filter(|(_, e)| !matches!(e, Edit::Keep(_))).map(|(i, _)| i).collect();
    let mut ranges: Vec<(usize, usize)> = Vec::new();
    for i in changed {
        let lo = i.saturating_sub(context);
        let hi = (i + context + 1).min(edits.len());
        match ranges.last_mut() {
            Some((_, end)) if *end >= lo => *end = hi,
            _ => ranges.push((lo, hi)),
        }
    }
    ranges
        .into_iter()
        .map(|(lo, hi)| {
            let before = &edits[..lo];
            Hunk {
                old_start: 1 + before.iter().filter(|e| !matches!(e, Edit::Insert(_))).count(),
                new_start: 1 + before.iter().filter(|e| !matches!(e, Edit::Delete(_))).count(),
                lines: edits[lo..hi].to_vec(),
            }
        })
        .collect()
}

fn print_unified(old: &str, new: &str) {
    let a: Vec<&str> = old.lines().collect();
    let b: Vec<&str> = new.lines().collect();
    let edits = diff(&a, &b);
    for hunk in hunks(&edits, 1) {
        let (oc, nc) = hunk.counts();
        println!("@@ -{},{} +{},{} @@", hunk.old_start, oc, hunk.new_start, nc);
        for e in &hunk.lines {
            let (sign, text) = match e {
                Edit::Keep(t) => (' ', t),
                Edit::Insert(t) => ('+', t),
                Edit::Delete(t) => ('-', t),
            };
            println!("{sign}{text}");
        }
    }
}

fn main() {
    let old = "fn main() {\n    let x = 1;\n    let y = 2;\n    print(x);\n}\n\n// end\n// of\n// file\n";
    let new = "fn main() {\n    let x = 10;\n    print(x);\n    print(x);\n}\n\n// end\n// of the\n// file\n// really\n";
    print_unified(old, new);

    let a: Vec<char> = "kitten".chars().collect();
    let b: Vec<char> = "sitting".chars().collect();
    let edits = diff(&a, &b);
    let mut line = String::new();
    for e in &edits {
        match *e {
            Edit::Keep(c) => line.push(c),
            Edit::Insert(c) => line.extend(['+', c]),
            Edit::Delete(c) => line.extend(['-', c]),
        }
    }
    println!("{line}");
    println!("lcs = {}", lcs_table(&a, &b)[0][0]);
    println!("{:?}", &edits[..3]);
    let same = diff(&[1, 2, 3], &[1, 2, 3]);
    println!("{}", same.iter().all(|e| matches!(e, Edit::Keep(_))));
}
