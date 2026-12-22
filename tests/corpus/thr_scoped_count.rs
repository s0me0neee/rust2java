use std::collections::BTreeMap;
use std::thread;

fn count_words(text: &str) -> BTreeMap<String, usize> {
    let mut m = BTreeMap::new();
    for w in text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
    {
        *m.entry(w.to_lowercase()).or_insert(0) += 1;
    }
    m
}

fn main() {
    let docs = vec![
        "The quick brown fox jumps over the lazy dog.",
        "A dog, a cat, and a fox walk into a bar.",
        "Quick thinking saves the day; the fox agrees.",
        "Lazy days are the best days.",
    ];
    let partials: Vec<BTreeMap<String, usize>> = thread::scope(|s| {
        let handles: Vec<_> = docs.iter().map(|d| s.spawn(move || count_words(d))).collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let mut total: BTreeMap<String, usize> = BTreeMap::new();
    for p in &partials {
        for (w, c) in p {
            *total.entry(w.clone()).or_insert(0) += c;
        }
    }
    let mut top: Vec<(&String, &usize)> = total.iter().collect();
    top.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
    for (w, c) in top.iter().take(5) {
        println!("{w:>6} {c}");
    }
    let numbers: Vec<u32> = (1..=1000).collect();
    let chunks: Vec<&[u32]> = numbers.chunks(250).collect();
    let mut sums = vec![0u64; chunks.len()];
    thread::scope(|s| {
        for (slot, chunk) in sums.iter_mut().zip(&chunks) {
            s.spawn(move || {
                *slot = chunk.iter().map(|&x| x as u64).sum();
            });
        }
    });
    println!("chunk sums {:?} total {}", sums, sums.iter().sum::<u64>());
}
