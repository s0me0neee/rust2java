use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::path::Path;

fn append(path: &Path, entry: &str) -> std::io::Result<usize> {
    let mut f = OpenOptions::new().create(true).append(true).open(path)?;
    f.write_all(entry.as_bytes())?;
    f.write_all(b"\n")?;
    Ok(entry.len() + 1)
}

fn main() {
    let dir = std::env::temp_dir().join("r2j_corpus_journal");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir(&dir).unwrap();
    let log = dir.join("journal.log");
    let mut written = 0;
    for (day, note) in [(1, "started"), (2, "fixed bug"), (3, "shipped")] {
        written += append(&log, &format!("day {day}: {note}")).unwrap();
    }
    let size = fs::metadata(&log).unwrap().len();
    println!("written {written} size {size}");
    let mut text = String::new();
    fs::File::open(&log).unwrap().read_to_string(&mut text).unwrap();
    let last = text.lines().last().unwrap_or("");
    println!("lines {} last '{}'", text.lines().count(), last);
    let archive = dir.join("journal.old");
    fs::rename(&log, &archive).unwrap();
    println!("renamed {} {}", log.exists(), archive.exists());
    fs::copy(&archive, &log).unwrap();
    let copy = fs::read_to_string(&log).unwrap();
    println!("copy equal {}", copy == text);
    let ext: Vec<String> = {
        let mut v: Vec<String> = fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter_map(|e| e.path().extension().map(|x| x.to_string_lossy().into_owned()))
            .collect();
        v.sort();
        v
    };
    println!("extensions {:?}", ext);
    println!("stem {:?}", archive.file_stem().and_then(|s| s.to_str()));
    fs::remove_dir_all(&dir).unwrap();
}
