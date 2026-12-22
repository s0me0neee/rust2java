use std::sync::mpsc::{channel, Receiver, Sender};
use std::thread;

fn stage<F>(input: Receiver<i64>, f: F) -> Receiver<i64>
where
    F: Fn(i64) -> Option<i64> + Send + 'static,
{
    let (tx, rx) = channel();
    thread::spawn(move || {
        for v in input {
            if let Some(out) = f(v) {
                if tx.send(out).is_err() {
                    break;
                }
            }
        }
    });
    rx
}

fn source(tx: Sender<i64>, n: i64) {
    for i in 1..=n {
        tx.send(i).unwrap();
    }
}

fn main() {
    let (tx, rx) = channel();
    let feeder = thread::spawn(move || source(tx, 30));
    let evens = stage(rx, |x| if x % 2 == 0 { Some(x) } else { None });
    let squared = stage(evens, |x| Some(x * x));
    let small = stage(squared, |x| if x < 500 { Some(x) } else { None });
    let collected: Vec<i64> = small.iter().collect();
    feeder.join().unwrap();
    println!("{:?}", collected);
    println!("sum = {}", collected.iter().sum::<i64>());
    let (tx, rx) = channel::<String>();
    let senders: Vec<_> = ["red", "green", "blue"]
        .iter()
        .map(|name| {
            let tx = tx.clone();
            let name = name.to_string();
            thread::spawn(move || {
                for k in 0..2 {
                    tx.send(format!("{name}-{k}")).unwrap();
                }
            })
        })
        .collect();
    drop(tx);
    for s in senders {
        s.join().unwrap();
    }
    let mut got: Vec<String> = rx.try_iter().collect();
    got.sort();
    println!("{}", got.join(","));
}
