use std::collections::{BTreeSet, HashMap, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Skill {
    Rust,
    Java,
    Sql,
    Go,
}

fn sorted<T: Ord + Clone>(s: &HashSet<T>) -> Vec<T> {
    let mut v: Vec<T> = s.iter().cloned().collect();
    v.sort();
    v
}

fn main() {
    let a: HashSet<i32> = (1..=8).collect();
    let b: HashSet<i32> = (5..=12).step_by(2).collect();
    println!("union {:?}", sorted(&a.union(&b).copied().collect()));
    println!("inter {:?}", sorted(&a.intersection(&b).copied().collect()));
    println!("a-b {:?}", sorted(&a.difference(&b).copied().collect()));
    println!("sym {:?}", sorted(&a.symmetric_difference(&b).copied().collect()));
    let small: HashSet<i32> = [2, 3].into();
    println!("{} {} {}", small.is_subset(&a), a.is_superset(&small), small.is_disjoint(&b));
    let both = &a & &b;
    let either = &a | &b;
    println!("{} {}", both.len(), either.len());

    let mut seen = HashSet::new();
    let words = "the cat saw the dog and the cat ran".split(' ');
    let mut dups = Vec::new();
    for w in words {
        if !seen.insert(w) {
            dups.push(w);
        }
    }
    println!("dups {:?}", dups);
    println!("unique {}", seen.len());
    println!("{}", seen.contains("dog"));
    seen.remove("dog");
    println!("{}", seen.contains("dog"));

    let mut people: HashMap<&str, HashSet<Skill>> = HashMap::new();
    people.entry("ana").or_default().extend([Skill::Rust, Skill::Go]);
    people.entry("ben").or_default().insert(Skill::Java);
    people.entry("ana").or_default().insert(Skill::Sql);
    people.entry("cid").or_default().extend(vec![Skill::Java, Skill::Rust, Skill::Sql]);
    let mut names: Vec<&&str> = people.keys().collect();
    names.sort();
    for n in names {
        println!("{n}: {:?}", sorted(&people[*n]));
    }
    let common = people.values().fold(None, |acc: Option<HashSet<Skill>>, s| match acc {
        None => Some(s.clone()),
        Some(c) => Some(c.intersection(s).copied().collect()),
    });
    println!("common {:?}", common.map(|c| sorted(&c)));
    let all: BTreeSet<Skill> = people.values().flatten().copied().collect();
    println!("all {:?}", all);
    let rustaceans = people.values().filter(|s| s.contains(&Skill::Rust)).count();
    println!("rust: {rustaceans}");

    let pts: HashSet<(i32, i32)> = [(0, 0), (1, 0), (0, 1), (1, 1), (5, 5)].into_iter().collect();
    let squares = pts
        .iter()
        .filter(|&&(x, y)| pts.contains(&(x + 1, y)) && pts.contains(&(x, y + 1)) && pts.contains(&(x + 1, y + 1)))
        .count();
    println!("unit squares {squares}");

    let x: BTreeSet<char> = "hello world".chars().filter(|c| c.is_alphabetic()).collect();
    let y: BTreeSet<char> = "lower".chars().collect();
    println!("{:?}", x.intersection(&y).collect::<String>());
    println!("{:?}", x.difference(&y).collect::<Vec<_>>());
    println!("{:?} {:?}", x.first(), x.last());
    println!("{:?}", x.iter().rev().take(3).collect::<String>());
    let z: BTreeSet<char> = &x - &y;
    println!("{}", z.len());
}
