mod reader;
use std::io::{self, BufRead};
fn main() {
    let first = reader::next();
    let mut s = String::new();
    io::stdin().lock().read_line(&mut s).unwrap();
    println!("{first} / {}", s.trim());
    println!("{} {}", reader::next(), reader::nargs());
    let rest: Vec<String> = io::stdin().lock().lines().map(|l| l.unwrap()).collect();
    println!("{}", rest.join("|"));
}
