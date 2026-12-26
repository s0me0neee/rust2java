use std::collections::{BTreeSet, HashMap, HashSet};

fn levenshtein(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, &cb) in b.iter().enumerate() {
            let cost = if ca == cb { diagonal } else { diagonal + 1 };
            diagonal = row[j + 1];
            row[j + 1] = cost.min(row[j] + 1).min(diagonal + 1);
        }
    }
    row[b.len()]
}

fn ngrams(text: &str, n: usize) -> HashSet<String> {
    let padded: Vec<char> = format!(" {} ", text.to_lowercase()).chars().collect();
    padded.windows(n).map(|w| w.iter().collect()).collect()
}

fn jaccard(a: &HashSet<String>, b: &HashSet<String>) -> f64 {
    let both = a.intersection(b).count();
    let any = a.union(b).count();
    if any == 0 { 1.0 } else { both as f64 / any as f64 }
}

fn soundex(word: &str) -> Option<String> {
    let code = |c: char| -> Option<char> {
        Some(match c.to_ascii_lowercase() {
            'b' | 'f' | 'p' | 'v' => '1',
            'c' | 'g' | 'j' | 'k' | 'q' | 's' | 'x' | 'z' => '2',
            'd' | 't' => '3',
            'l' => '4',
            'm' | 'n' => '5',
            'r' => '6',
            _ => return None,
        })
    };
    let first = word.chars().find(|c| c.is_ascii_alphabetic())?;
    let mut out = String::from(first.to_ascii_uppercase());
    let mut last = code(first);
    for c in word.chars().skip(1) {
        let cur = code(c);
        if cur.is_some() && cur != last {
            out.push(cur.unwrap());
        }
        if !matches!(c, 'h' | 'w') {
            last = cur;
        }
    }
    out.truncate(4);
    Some(format!("{out:0<4}"))
}

struct Index<'a> {
    docs: Vec<&'a str>,
    terms: HashMap<String, HashMap<usize, u32>>,
}

impl<'a> Index<'a> {
    fn new(docs: &[&'a str]) -> Self {
        let mut terms: HashMap<String, HashMap<usize, u32>> = HashMap::new();
        for (i, doc) in docs.iter().enumerate() {
            for word in doc.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()) {
                *terms.entry(word.to_lowercase()).or_default().entry(i).or_insert(0) += 1;
            }
        }
        Index { docs: docs.to_vec(), terms }
    }

    fn search(&self, query: &str) -> Vec<(f64, &'a str)> {
        let mut scores: HashMap<usize, f64> = HashMap::new();
        for term in query.split(' ') {
            let Some(postings) = self.terms.get(term) else { continue };
            let idf = (self.docs.len() as f64 / postings.len() as f64).ln() + 1.0;
            for (&doc, &tf) in postings {
                *scores.entry(doc).or_insert(0.0) += f64::from(tf) * idf;
            }
        }
        let mut hits: Vec<(f64, usize)> = scores.into_iter().map(|(d, s)| (s, d)).collect();
        hits.sort_by(|(s1, d1), (s2, d2)| s2.total_cmp(s1).then(d1.cmp(d2)));
        hits.into_iter().map(|(s, d)| (s, self.docs[d])).collect()
    }

    fn suggest(&self, word: &str) -> Option<&str> {
        self.terms
            .keys()
            .map(|t| (levenshtein(word, t), t.as_str()))
            .filter(|&(d, _)| d <= 2)
            .min()
            .map(|(_, t)| t)
    }
}

fn main() {
    for (a, b) in [("kitten", "sitting"), ("", "abc"), ("flaw", "lawn"), ("same", "same")] {
        println!("{a:?} {b:?} {}", levenshtein(a, b));
    }
    let base = ngrams("nightly", 2);
    let mut scored: Vec<(&str, f64)> = ["night", "nacht", "nightly", "lightning"].iter().map(|w| (*w, jaccard(&base, &ngrams(w, 2)))).collect();
    scored.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
    for (w, s) in &scored {
        println!("{w:<10} {s:.3}");
    }
    println!("{:?}", ngrams("ab", 3).into_iter().collect::<BTreeSet<_>>());
    println!("{:?}", ["Robert", "Rupert", "Ashcraft", "Tymczak", "Lee", "42"].map(soundex));
    let index = Index::new(&[
        "The cat sat on the mat.",
        "A dog and a cat, and another cat!",
        "Dogs chase cats; the mat is red.",
        "Nothing here",
    ]);
    for q in ["cat mat", "the dog", "zebra"] {
        let hits = index.search(q);
        println!("{q}: {} hits", hits.len());
        for (score, doc) in hits {
            println!("  {score:.4} {doc}");
        }
    }
    println!("{:?} {:?}", index.suggest("nothin"), index.suggest("xylophone"));
}
