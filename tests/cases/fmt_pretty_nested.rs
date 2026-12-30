use std::collections::{BTreeMap, BTreeSet};
#[derive(Debug)]
struct P {
    x: i32,
    name: String,
    t: (i32,),
    e: Vec<i32>,
    o: Option<Box<P>>,
    m: BTreeMap<String, Vec<i32>>,
    u: U,
    s: BTreeSet<char>,
}
#[derive(Debug)]
struct U;
#[derive(Debug)]
struct Empty {}
fn main() {
    let p = P {
        x: 1,
        name: "a, {b} \"q\" (c".into(),
        t: (5,),
        e: vec![],
        o: None,
        m: BTreeMap::from([("k: 1".to_string(), vec![1, 2])]),
        u: U,
        s: ['\'', ','].into(),
    };
    println!("{:#?}", p);
    let q = P {
        x: 2,
        name: String::new(),
        t: (6,),
        e: vec![7],
        o: Some(Box::new(p)),
        m: BTreeMap::new(),
        u: U,
        s: BTreeSet::new(),
    };
    println!("{:#?}", q);
    println!(
        "{:#?} {:#?} {:#?}",
        Empty {},
        (),
        ((1, "x"), [Some(1.5), None])
    );
}
