// Shapes found by the gen_* corpus batch: std methods as function values, Option sums,
// `?` inside filter_map, const-generic arrays, lambda-bound casts, shared lists in lambdas.
use std::cell::RefCell;
use std::rc::Rc;

struct Row {
    name: String,
    score: u32,
}

fn total<const N: usize>(a: [i32; N]) -> i32 {
    a.iter().sum::<i32>() + a.len() as i32
}

fn rows(text: &str) -> Vec<Row> {
    text.lines()
        .filter_map(|l| {
            let (name, score) = l.split_once(':')?;
            let score = score.trim().parse().ok()?;
            Some(Row { name: name.to_string(), score })
        })
        .collect()
}

fn letters(s: &str) -> Vec<char> {
    s.chars().filter(|c| c.is_alphabetic()).collect()
}

fn main() {
    let ok: Result<Vec<i32>, _> = "4,8,15".split(',').map(str::parse::<i32>).collect();
    let bad: Result<Vec<i64>, _> = "1,x".split(',').map(str::parse::<i64>).collect();
    let floats: Vec<f64> = "1.5 2".split(' ').map(str::parse).map(Result::unwrap).collect();
    let bytes: Vec<u8> = "7 x 300 9".split(' ').map(str::parse).filter_map(Result::ok).collect();
    println!("{:?} {} {:?} {:?}", ok, bad.is_err(), floats, bytes);

    let some: Option<i32> = [Some(1), Some(2)].into_iter().sum();
    let none: Option<i32> = [Some(1), None].into_iter().sum();
    let prod: Option<u64> = vec![Some(3u64), Some(4)].into_iter().product();
    let parsed: Option<f64> = ["1.5", "2"].iter().map(|s| s.parse::<f64>().ok()).sum();
    println!("{:?} {:?} {:?} {:?}", some, none, prod, parsed);

    for r in rows("ann: 3\nbad line\nbo: x\ncy: 12") {
        println!("{} {}", r.name, r.score);
    }

    println!("{} {}", total([1, 2, 3]), total([5; 4]));

    // A `char c2` elsewhere must not make the stream's `(char)` cast look redundant.
    let c2 = 'z';
    println!("{:?} {}", letters("a1b2"), c2);

    let log = Rc::new(RefCell::new(Vec::new()));
    let handles: Vec<Rc<RefCell<Vec<i32>>>> = (0..3).map(|_| Rc::clone(&log)).collect();
    for (i, h) in handles.iter().enumerate() {
        h.borrow_mut().push(i as i32);
    }
    println!("{:?} {}", log.borrow(), handles.len());
}
