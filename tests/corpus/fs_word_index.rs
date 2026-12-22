use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

fn dir() -> PathBuf {
    std::env::temp_dir().join("r2j_corpus_word_index")
}

fn main() {
    let root = dir();
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("create dir");
    let docs = [
        ("a.txt", "the quick brown fox\njumps over the lazy dog"),
        ("b.txt", "The dog sleeps. The fox runs!"),
        ("c.txt", ""),
    ];
    for (name, text) in docs {
        fs::write(root.join(name), text).expect("write");
    }
    let mut index: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut names: Vec<String> = fs::read_dir(&root)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    for name in &names {
        let text = fs::read_to_string(root.join(name)).unwrap();
        let lines = text.lines().count();
        println!("{name}: {} bytes, {lines} lines", text.len());
        for word in text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()) {
            let files = index.entry(word.to_lowercase()).or_default();
            if !files.contains(name) {
                files.push(name.clone());
            }
        }
    }
    for (word, files) in index.iter().filter(|(_, f)| f.len() > 1) {
        println!("{word} -> {}", files.join(" "));
    }
    let missing = root.join("nope.txt");
    match fs::read_to_string(&missing) {
        Ok(_) => println!("unexpected"),
        Err(e) => println!("missing: {:?}", e.kind()),
    }
    println!("exists {} {}", root.join("a.txt").exists(), missing.exists());
    fs::remove_file(root.join("c.txt")).unwrap();
    println!("left {}", fs::read_dir(&root).unwrap().count());
    fs::remove_dir_all(&root).unwrap();
    println!("cleaned {}", !root.exists());
}
