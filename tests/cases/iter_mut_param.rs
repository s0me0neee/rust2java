// Helpers that pull from a `&mut` iterator leave the rest for the caller.
use std::io::{stdin, Read};
fn read_vec<'a>(it: &mut impl Iterator<Item = &'a str>, n: usize) -> Vec<i64> {
    it.take(n).map(|x| x.parse().unwrap()).collect()
}
fn skip_one<I>(it: &mut I)
where
    I: Iterator<Item = char>,
{
    it.next();
}
fn peek_digit(it: &mut std::iter::Peekable<std::str::Chars>) -> bool {
    it.peek().is_some_and(|c| c.is_ascii_digit())
}
fn rest_sum(it: &mut impl Iterator<Item = i64>) -> i64 {
    it.sum()
}
fn first_line(it: &mut impl Iterator<Item = String>) -> Option<String> {
    it.next()
}
fn main() {
    let mut s = String::new();
    stdin().read_to_string(&mut s).unwrap();
    let mut ws = s.split_whitespace();
    let n: usize = ws.next().unwrap().parse().unwrap();
    let v = read_vec(&mut ws, n);
    let w = read_vec(&mut ws, 2);
    let mut cs = "x12".chars();
    skip_one(&mut cs);
    let left: String = cs.collect();
    let mut pk = "7a".chars().peekable();
    let d = peek_digit(&mut pk);
    let total = rest_sum(&mut v.iter().copied());
    let a = 5;
    let mut lines = vec!["only".to_string()].into_iter();
    let f = first_line(&mut lines);
    let g = first_line(&mut lines);
    let f = f.unwrap_or_default();
    let g = g.unwrap_or("none".to_string());
    println!("{:?} {:?} {left} {d} {total} {a} {f} {g}", v, w);
}
