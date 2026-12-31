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

#[test]
fn ambiguous_or_untracked_uses_are_reported() {
    let work = tempfile::tempdir().unwrap();
    let source = work.path().join("limits.rs");
    std::fs::write(
        &source,
        r#"use std::any::Any;
use std::sync::mpsc::{Sender, channel};
struct Job { tx: Sender<i32> }
trait Show { fn show(&self) -> String; }
impl Show for i32 { fn show(&self) -> String { "i32".into() } }
impl Show for u16 { fn show(&self) -> String { "u16".into() } }
struct MapWith<I, F> { it: I, f: F }
impl<A, B, I: Iterator<Item = A>, F: Fn(A) -> B> Iterator for MapWith<I, F> {
    type Item = B;
    fn next(&mut self) -> Option<B> { self.it.next().map(|a| (self.f)(a)) }
}
#[derive(Clone)]
struct P { x: i32 }
trait Peek<T> { fn peek(&self) -> Option<T>; }
struct Bag<T> { v: Vec<T> }
impl<T: Clone> Peek<T> for Bag<T> { fn peek(&self) -> Option<T> { self.v.last().cloned() } }
trait Bump { fn bump(&mut self); }
impl Bump for i32 { fn bump(&mut self) { *self += 1; } }
fn bump_any<T: Bump>(t: &mut T) { t.bump(); }
enum Pet { Dog(u8), Fish }
impl Bump for Pet { fn bump(&mut self) { if let Pet::Dog(age) = self { *age += 1; } } }
fn main() {
    let (tx, rx) = channel();
    let job = Job { tx };
    job.tx.send(1).unwrap();
    println!("{:?}", rx.recv());
    let shown: Vec<Box<dyn Show>> = vec![Box::new(1i32), Box::new(2u16)];
    println!("{}", shown[0].show());
    let any: Vec<Box<dyn Any>> = vec![Box::new(1i32), Box::new(2u16)];
    println!("{:?}", any[0].downcast_ref::<i32>());
    println!("{}", MapWith { it: 0..3, f: |x| x + 1 }.count());
    let bag = Bag { v: vec![P { x: 1 }] };
    let mut p = bag.peek().unwrap();
    p.x = 2;
    println!("{} {}", p.x, bag.v[0].x);
    let mut n = 1;
    bump_any(&mut n);
    let mut pet = Pet::Dog(1);
    pet.bump();
    println!("{n} {}", '\u{1F600}');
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
        "`Sender` stored in a field",
        "`show` called on a type parameter or `dyn` when `i32` and `u16` implement it differently",
        "downcast to `i32` when a `u16` is also stored as `dyn Any`",
        "impl type parameter `B` that the type itself does not have",
        "copying a `T` in a trait method",
        "a `&mut self` call on a type parameter or `dyn` that may be a number, String or Option",
        "a trait method that changes its `self` enum",
        "char literal outside the BMP",
    ] {
        assert!(stderr.contains(expected), "missing {expected}: {stderr}");
    }
}

#[test]
fn calls_with_no_java_equivalent_are_reported() {
    let work = tempfile::tempdir().unwrap();
    let source = work.path().join("calls.rs");
    std::fs::write(
        &source,
        r#"use std::fmt;
use std::io::Write;
struct Mixed(i32);
impl fmt::Display for Mixed {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        if self.0 < 0 { return write!(f, "minus"); }
        f.pad("plus")
    }
}
fn greet<W: Write>(w: &mut W) { writeln!(w, "hi").unwrap(); }
trait Rule<T> { fn check(&self, t: &T) -> bool; }
struct Both<A, B>(A, B);
impl<T, A: Rule<T>, B: Rule<T>> Rule<T> for Both<A, B> {
    fn check(&self, t: &T) -> bool { self.0.check(t) && self.1.check(t) }
}
trait Graph { type Node: Ord; fn first(&self) -> Self::Node; }
struct Grid;
impl Graph for Grid { type Node = (i32, i32); fn first(&self) -> (i32, i32) { (0, 0) } }
fn width(mut r: std::ops::Range<i32>) -> i32 { if r.any(|x| x == 3) { r.end - r.start } else { 0 } }
trait Conv<T> { fn conv(&self, t: T) -> T; fn two(&self, t: T) -> T { self.conv(t) } }
impl Conv<i32> for Grid { fn conv(&self, t: i32) -> i32 { t } }
impl Conv<bool> for Grid { fn conv(&self, t: bool) -> bool { !t } }
trait Get<T> { fn get(&self) -> T; }
impl Get<i32> for Grid { fn get(&self) -> i32 { 1 } }
impl Get<bool> for Grid { fn get(&self) -> bool { true } }
fn main() {
    println!("{} {}", Grid.two(1), Grid.two(true));
    println!("{:>8}", Mixed(1));
    let mut bytes: Vec<u8> = Vec::new();
    greet(&mut bytes);
    println!("{}", bytes.len());
    println!("{:?} {}", Grid.first(), width(2..5));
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
        "a width on a type whose Display pads only some of its text",
        "this as a `Write` (only the program's output is)",
        "impl type parameter `T` that the type itself does not have",
        "associated type `Node: Ord` that Java can't compare",
        "using up part of a range that is read later",
        "a second `Conv` for one type, where the program takes any `Conv`",
        "a second `Get` for one type whose methods look the same to Java",
    ] {
        assert!(stderr.contains(expected), "missing {expected}: {stderr}");
    }
}
