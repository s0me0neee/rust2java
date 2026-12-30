use std::process::Command;

// What the transpiler prints for `source`, and its exit code.
fn report(name: &str, source: &str, flags: &[&str]) -> (String, Option<i32>) {
    let work = tempfile::tempdir().unwrap();
    std::fs::write(work.path().join(name), source).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_rust2java"))
        .current_dir(work.path())
        .args(flags)
        .args([name, "-o", "out"])
        .output()
        .unwrap();
    (String::from_utf8(out.stderr).unwrap(), out.status.code())
}

fn has(text: &str, wanted: &[&str]) {
    for w in wanted {
        assert!(text.contains(w), "missing {w}:\n{text}");
    }
}

#[test]
fn errors_show_their_source_line_and_a_hint() {
    let source = "struct Guard;\n/// Says bye.\nimpl Drop for Guard {\n    fn drop(&mut self) {}\n}\nfn main() {\n    let _g = Guard;\n    lost(1);\n}\n";
    let (text, code) = report("drop.rs", source, &[]);
    assert_eq!(code, Some(1));
    has(
        &text,
        &[
            "error: unsupported: `impl Drop` (Java has no destructors)\n",
            "[ drop.rs:3:1 ]",
            "3 │ impl Drop for Guard {",
            "Help: call a method of your own",
            "[ drop.rs:8:5 ]",
            "does `cargo check` accept this program?",
            "2 errors\n",
        ],
    );
    // Not a terminal: no color codes.
    assert!(!text.contains('\u{1b}'), "{text}");
}

#[test]
fn a_syntax_error_is_the_only_thing_reported() {
    let (text, code) = report(
        "bad.rs",
        "fn main() {\n    let x = 5 +;\n    println!(\"{}\", x);\n}\n",
        &[],
    );
    assert_eq!(code, Some(1));
    has(
        &text,
        &[
            "error: syntax error",
            "[ bad.rs:2:16 ]",
            "expected expression",
        ],
    );
    assert!(!text.contains("unsupported"), "{text}");
}

#[test]
fn java_that_behaves_differently_gets_a_warning() {
    let source = r#"use std::collections::VecDeque;
fn main() {
    let s = "héllo 😀";
    println!("{} {}", s.len(), s.chars().count());
    let dq: VecDeque<i32> = (0..5).collect();
    let i = 2;
    println!("{}", dq[i] + dq[i + 1]);
    println!("{:?}", dq.get(5_000_000_000));
    let h = std::thread::spawn(|| 5);
    println!("{}", h.join().unwrap());
}
"#;
    let (text, code) = report("warn.rs", source, &[]);
    assert_eq!(code, Some(0));
    has(
        &text,
        &[
            "warning: string lengths and offsets differ for text that isn't ASCII",
            "[ warn.rs:4:23 ]",
            "this text isn't ASCII",
            "warning: characters outside the BMP are two Java `char`s",
            "warning: indexing a `VecDeque` takes O(i) in Java",
            "warning: this `usize` is too large for a Java `int`",
            "warning: only one thread runs at a time in the Java",
            "5 warnings\n",
        ],
    );
}

#[test]
fn no_warning_without_a_reason() {
    let source = "fn main() {\n    let s = \"hello\";\n    println!(\"→ {} {:?}\", s.len(), s.find('l'));\n}\n";
    let (text, code) = report("plain.rs", source, &["-q"]);
    assert_eq!((text.as_str(), code), ("", Some(0)));
}
