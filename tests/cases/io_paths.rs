use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

fn describe(p: &Path) -> String {
    format!(
        "{} name={:?} ext={:?} stem={:?} parent={:?} abs={}",
        p.display(),
        p.file_name().and_then(|s| s.to_str()),
        p.extension().map(|s| s.to_string_lossy().into_owned()),
        p.file_stem().and_then(|s| s.to_str()),
        p.parent().map(|q| q.display().to_string()),
        p.is_absolute()
    )
}

fn touch(dir: &Path, name: &str) -> io::Result<u64> {
    let p = dir.join(name);
    let mut f = OpenOptions::new().create(true).append(true).open(&p)?;
    f.write_all(name.as_bytes())?;
    Ok(fs::metadata(&p)?.len())
}

fn main() {
    for s in ["/tmp/a/b.txt", "rel/x.tar.gz", ".bashrc", "noext", "dir/", "/", "a/..", "f."] {
        println!("{}", describe(Path::new(s)));
    }
    let mut p = PathBuf::from("base");
    p.push("sub");
    p.push("leaf.rs");
    println!("{} {:?}", p.display(), p);
    println!("{}", Path::new("x").join("/abs").display());
    println!("{}", PathBuf::new().join("only").display());

    let dir = std::env::temp_dir().join("r2j_case_io_paths");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("nested/deep")).unwrap();
    println!("dir {} nested {}", dir.is_dir(), dir.join("nested").exists());
    println!("touch {:?}", touch(&dir, "a.txt").unwrap());
    println!("touch {:?}", touch(&dir, "a.txt").unwrap());
    let copied = fs::copy(dir.join("a.txt"), dir.join("b.txt")).unwrap();
    println!("copied {copied} file {}", dir.join("b.txt").is_file());
    fs::rename(dir.join("b.txt"), dir.join("c.txt")).unwrap();
    let mut names: Vec<String> = fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .collect();
    names.sort();
    println!("{names:?}");
    match fs::remove_file(dir.join("missing")) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => println!("missing: {:?}", e.kind()),
        other => println!("unexpected {:?}", other.is_ok()),
    }
    match fs::create_dir(&dir) {
        Err(e) => println!("again: {:?} {}", e.kind(), e.kind() == io::ErrorKind::AlreadyExists),
        Ok(()) => println!("created twice"),
    }
    fs::remove_dir_all(&dir).unwrap();
    println!("gone {}", !dir.exists());
    println!("remove again ok={}", fs::remove_dir_all(&dir).is_ok());
}
