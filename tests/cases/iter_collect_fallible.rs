use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::process::ExitCode;
#[derive(Debug, Clone, PartialEq)]
enum Tok { Num(i64), Op(char), End }
fn pairs(s: &str) -> Result<BTreeMap<String, i32>, String> {
    s.split(',')
        .map(|p| {
            let (k, v) = p.split_once('=').ok_or(format!("no = in {p}"))?;
            let v = v.parse::<i32>().map_err(|e| format!("{k}: {e}"))?;
            Ok((k.to_string(), v))
        })
        .collect()
}
fn digits(s: &str) -> Option<BTreeSet<u32>> { s.chars().map(|c| c.to_digit(10)).collect() }
fn queue(s: &str) -> Result<VecDeque<u8>, std::num::ParseIntError> { s.split(' ').map(str::parse).collect() }
fn index(s: &str) -> Option<HashMap<char, usize>> {
    s.char_indices().map(|(i, c)| c.is_alphabetic().then_some((c, i))).collect()
}
fn check(v: &[i32]) -> Result<(), String> {
    v.iter().map(|&x| if x < 0 { Err(format!("negative {x}")) } else { Ok(()) }).collect()
}
fn smaller<T: Ord + Copy>(a: T, b: T) -> (T, T) { (a.min(b), a.max(b)) }
fn main() -> ExitCode {
    println!("{:?} {:?} {:?}", pairs("b=2,a=1"), pairs("a=1,b"), pairs("x=y"));
    println!("{:?} {:?}", digits("3123"), digits("12a"));
    println!("{:?} {:?}", queue("1 2 3"), queue("1 300"));
    println!("{:?} {:?}", index("ab").map(|m| m[&'b']), index("a1"));
    println!("{:?} {:?}", check(&[1, 2]), check(&[1, -2]));
    println!("{:?} {:?}", smaller(4, 2), smaller("x", "y"));
    let toks: Vec<(usize, Tok)> = "1+".chars().enumerate().map(|(i, c)| {
        if let Some(d) = c.to_digit(10) { (i, Tok::Num(d as i64)) } else { (i, Tok::Op(c)) }
    }).collect();
    println!("{toks:?}");
    for t in [Tok::Num(1), Tok::Op('-'), Tok::End] { print!("{t:?} "); }
    println!();
    println!("{}", ["ab", "c"].iter().map(|s| s.as_bytes()).map(|b| b.len()).sum::<usize>());
    println!("{:?}", ["ab", "c"].into_iter().flat_map(str::bytes).collect::<Vec<u8>>());
    println!("{:?}", ["ab", "c"].into_iter().map(str::as_bytes).collect::<Vec<_>>());
    if toks.len() > 5 { return ExitCode::SUCCESS; }
    if toks.len() > 3 { ExitCode::FAILURE } else { ExitCode::from(7) }
}
