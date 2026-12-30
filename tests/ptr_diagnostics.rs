use std::process::Command;

#[test]
fn unsupported_pointer_operations_are_reported() {
    let work = tempfile::tempdir().unwrap();
    let source = work.path().join("unsupported.rs");
    std::fs::write(
        &source,
        r#"use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::{Mutex, MutexGuard};
trait Shape { fn area(&self) -> i32; }
struct Dot; impl Shape for Dot { fn area(&self) -> i32 { 0 } }
struct Tally { n: Mutex<i32> }
impl Tally { fn open(&self) -> MutexGuard<'_, i32> { self.n.lock().unwrap() } }
fn bump(mut g: MutexGuard<'_, i32>) { *g += 1; }
fn main() {
    let t = Tally { n: Mutex::new(1) };
    *t.open() += 1;
    { let mut g = t.open(); *g += 1; }
    bump(t.n.lock().unwrap());
    let a = Rc::new(1);
    let b = Rc::new(1);
    println!("{}", Rc::ptr_eq(&a, &b));
    println!("{}", Rc::strong_count(&a));
    let c = Cell::new(1);
    println!("{c:?}");
    let shared: Rc<RefCell<Box<dyn Shape>>> = Rc::new(RefCell::new(Box::new(Dot)));
    shared.replace(Box::new(Dot));
    *shared.borrow_mut() = Box::new(Dot);
    println!("{}", shared.borrow().area());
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
        "`Rc::ptr_eq` on erased immutable values",
        "`Rc::strong_count`/`weak_count`",
        "Debug/Display of a `Cell`/`RefCell` value",
        "replacing a shared object-backed cell",
        "replacing a shared object through a guard",
        "a guard returned by a function",
        "a guard from anything but its cell",
        "a guard passed to a function",
    ] {
        assert!(stderr.contains(expected), "missing {expected}: {stderr}");
    }
}

#[test]
fn writes_java_would_lose_are_reported() {
    let work = tempfile::tempdir().unwrap();
    let source = work.path().join("lost.rs");
    std::fs::write(
        &source,
        r#"use std::rc::Rc;
trait State { fn next(&self) -> Box<dyn State>; }
struct A;
impl State for A { fn next(&self) -> Box<dyn State> { Box::new(A) } }
fn go(s: &mut Box<dyn State>) { *s = s.next(); }
fn skip(s: &mut &[i32]) { *s = &s[1..]; }
fn share(r: &mut Rc<Vec<i32>>) { *r = Rc::new(vec![]); }
fn take(r: &mut Rc<Vec<i32>>) -> Rc<Vec<i32>> { std::mem::take(r) }
fn inc(n: &mut i32) -> i32 { *n += 1; *n }
fn main() {
    let mut s: Box<dyn State> = Box::new(A);
    go(&mut s);
    let mut all = &[1, 2][..];
    skip(&mut all);
    let mut r = Rc::new(vec![1]);
    share(&mut r);
    println!("{} {}", take(&mut r).len(), all.len());
    let mut v = vec![Some(1), None];
    let n: i32 = v.iter_mut().flatten().map(|n| inc(n)).sum();
    println!("{n} {v:?}");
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
    for line in [5, 6, 7, 8] {
        let at = format!("lost.rs:{line}:");
        let whole = "replacing the whole value behind this `&mut`";
        let lines: Vec<&str> = stderr.lines().collect();
        assert!(
            lines
                .windows(2)
                .any(|l| l[0].contains(whole) && l[1].contains(&at)),
            "line {line}: {stderr}"
        );
    }
    assert!(
        stderr.contains("passing on this `&mut` to a value Java can't share"),
        "{stderr}"
    );
}
