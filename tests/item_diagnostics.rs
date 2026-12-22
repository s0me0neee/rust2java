use std::process::Command;

#[test]
fn items_java_cannot_express_are_reported() {
    let work = tempfile::tempdir().unwrap();
    let source = work.path().join("items.rs");
    std::fs::write(
        &source,
        r#"struct Guard(i32);
impl Drop for Guard {
    fn drop(&mut self) { println!("drop {}", self.0); }
}
async fn later() -> i32 { 1 }
fn main() {
    let _g = Guard(1);
    let _ = later();
}"#,
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_rust2java"))
        .arg(&source)
        .arg("-o")
        .arg(work.path().join("out"))
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success());
    for expected in [
        "`impl Drop` (Java has no destructors)",
        "`async fn` (a non-goal)",
    ] {
        assert!(stderr.contains(expected), "missing {expected}: {stderr}");
    }
}
