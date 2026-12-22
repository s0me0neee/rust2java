// Inline-captured consts and statics: `{N}` names an item, not a local.
use std::f64::consts::PI;

mod lim {
    pub const MAX: u32 = 9;
}
use lim::MAX;

const fn sq(x: i32) -> i32 {
    x * x
}
const N: i32 = sq(4);
static NAME: &str = "app";
const TAGS: [&str; 2] = ["a", "b"];

fn main() {
    println!("{N} {NAME} {MAX} {PI:.3}");
    println!("{TAGS:?} {N:>4}|");
    let n = N + 1;
    println!("{n}");
}
