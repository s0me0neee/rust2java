use std::collections::HashMap;
use std::io::{self, BufRead};

#[derive(Debug, Clone)]
enum Job {
    Num(i64),
    Op(String, char, String),
}

fn eval(name: &str, jobs: &HashMap<String, Job>, memo: &mut HashMap<String, i64>) -> i64 {
    if let Some(&v) = memo.get(name) {
        return v;
    }
    let v = match &jobs[name] {
        Job::Num(n) => *n,
        Job::Op(a, op, b) => {
            let (x, y) = (eval(a, jobs, memo), eval(b, jobs, memo));
            match op {
                '+' => x + y,
                '-' => x - y,
                '*' => x * y,
                '/' => x / y,
                _ => panic!("bad op {op}"),
            }
        }
    };
    memo.insert(name.to_string(), v);
    v
}

fn depends_on_human(name: &str, jobs: &HashMap<String, Job>) -> bool {
    name == "humn"
        || match &jobs[name] {
            Job::Num(_) => false,
            Job::Op(a, _, b) => depends_on_human(a, jobs) || depends_on_human(b, jobs),
        }
}

fn solve(name: &str, want: i64, jobs: &HashMap<String, Job>) -> i64 {
    if name == "humn" {
        return want;
    }
    let Job::Op(a, op, b) = &jobs[name] else { unreachable!() };
    let left = depends_on_human(a, jobs);
    let other = eval(if left { b } else { a }, jobs, &mut HashMap::new());
    let next = match (op, left) {
        ('+', _) => want - other,
        ('*', _) => want / other,
        ('-', true) => want + other,
        ('-', false) => other - want,
        ('/', true) => want * other,
        ('/', false) => other / want,
        _ => unreachable!(),
    };
    solve(if left { a } else { b }, next, jobs)
}

fn main() {
    let mut jobs = HashMap::new();
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let (name, rest) = line.split_once(": ").unwrap();
        let parts: Vec<&str> = rest.split(' ').collect();
        let job = match parts.as_slice() {
            [n] => Job::Num(n.parse().unwrap()),
            [a, op, b] => Job::Op(a.to_string(), op.chars().next().unwrap(), b.to_string()),
            _ => panic!("bad line"),
        };
        jobs.insert(name.to_string(), job);
    }
    let mut memo = HashMap::new();
    println!("part 1: {}", eval("root", &jobs, &mut memo));
    let Some(Job::Op(a, _, b)) = jobs.get("root").cloned() else { return };
    let (h, other) = if depends_on_human(&a, &jobs) { (a, b) } else { (b, a) };
    let target = eval(&other, &jobs, &mut HashMap::new());
    println!("part 2: {}", solve(&h, target, &jobs));
    println!("memo size {}", memo.len());
}
