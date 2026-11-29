use std::collections::{BTreeMap, HashSet};

fn is_palindrome(s: &str) -> bool {
    let cleaned: Vec<char> = s.chars().filter(|c| c.is_alphanumeric()).map(|c| c.to_ascii_lowercase()).collect();
    cleaned.iter().eq(cleaned.iter().rev())
}

fn caesar(s: &str, k: u8) -> String {
    s.chars()
        .map(|c| {
            if c.is_ascii_lowercase() {
                (((c as u8 - b'a' + k) % 26) + b'a') as char
            } else if c.is_ascii_uppercase() {
                (((c as u8 - b'A' + k) % 26) + b'A') as char
            } else {
                c
            }
        })
        .collect()
}

fn run_length(s: &str) -> String {
    let mut out = String::new();
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let mut j = i;
        while j < chars.len() && chars[j] == chars[i] {
            j += 1;
        }
        if j - i > 1 {
            out.push_str(&(j - i).to_string());
        }
        out.push(chars[i]);
        i = j;
    }
    out
}

fn main() {
    let text = "The quick brown fox jumps over the lazy dog. The dog sleeps; the fox runs!";
    let words: Vec<String> = text
        .split(|c: char| !c.is_alphabetic())
        .filter(|w| !w.is_empty())
        .map(|w| w.to_lowercase())
        .collect();
    println!("{} words, {} unique", words.len(), words.iter().collect::<HashSet<_>>().len());

    let mut freq: BTreeMap<&str, usize> = BTreeMap::new();
    for w in &words {
        *freq.entry(w.as_str()).or_default() += 1;
    }
    let mut ranked: Vec<(&str, usize)> = freq.iter().map(|(w, c)| (*w, *c)).collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    for (w, c) in ranked.iter().take(4) {
        println!("{:>6} {}", w, "*".repeat(*c));
    }

    let mut lens: Vec<usize> = words.iter().map(|w| w.len()).collect();
    lens.sort_unstable();
    lens.dedup();
    println!("lengths {:?} has 5: {:?} has 7: {:?}", lens, lens.binary_search(&5), lens.binary_search(&7));

    for s in ["A man, a plan, a canal: Panama", "hello", "No 'x' in Nixon"] {
        println!("{:?} palindrome={}", s, is_palindrome(s));
    }
    let secret = caesar("Hello, World!", 3);
    println!("{} -> {}", secret, caesar(&secret, 23));
    println!("{}", run_length("aaabccddddde"));

    let reversed: String = text.split_whitespace().rev().take(3).collect::<Vec<_>>().join(" ");
    println!("last three reversed: {}", reversed);
    let caps: String = text.split_whitespace().filter_map(|w| w.chars().next()).filter(|c| c.is_uppercase()).collect();
    println!("capitals: {}", caps);
    if let Some((i, c)) = text.char_indices().find(|(_, c)| *c == ';') {
        println!("semicolon at {} -> {:?}", i, &text[i + 2..i + 2 + 3]);
        println!("{:?}", c);
    }
    let vowels = text.bytes().filter(|b| b"aeiouAEIOU".contains(b)).count();
    println!("vowels={} trimmed={:?}", vowels, "  padded\t".trim_end());
}
