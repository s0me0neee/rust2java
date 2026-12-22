use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread;

#[derive(Debug)]
enum Job {
    Square(u64),
    Factor(u64),
    Stop,
}

fn factor(mut n: u64) -> Vec<u64> {
    let mut out = Vec::new();
    let mut d = 2;
    while d * d <= n {
        while n % d == 0 {
            out.push(d);
            n /= d;
        }
        d += 1;
    }
    if n > 1 {
        out.push(n);
    }
    out
}

fn main() {
    let (job_tx, job_rx) = mpsc::channel::<Job>();
    let (res_tx, res_rx) = mpsc::channel::<(usize, String)>();
    let job_rx = Arc::new(Mutex::new(job_rx));
    let mut workers = Vec::new();
    for id in 0..3 {
        let rx = Arc::clone(&job_rx);
        let tx = res_tx.clone();
        workers.push(thread::spawn(move || {
            let mut done = 0;
            loop {
                let job = rx.lock().unwrap().recv();
                match job {
                    Ok(Job::Square(n)) => {
                        tx.send((id, format!("{n}^2 = {}", n * n))).unwrap();
                        done += 1;
                    }
                    Ok(Job::Factor(n)) => {
                        tx.send((id, format!("{n} = {:?}", factor(n)))).unwrap();
                        done += 1;
                    }
                    Ok(Job::Stop) | Err(_) => break,
                }
            }
            done
        }));
    }
    drop(res_tx);
    let jobs = vec![
        Job::Square(12),
        Job::Factor(360),
        Job::Square(7),
        Job::Factor(97),
        Job::Factor(1001),
        Job::Square(100),
    ];
    let count = jobs.len();
    for j in jobs {
        job_tx.send(j).unwrap();
    }
    for _ in 0..3 {
        job_tx.send(Job::Stop).unwrap();
    }
    let mut lines: Vec<String> = res_rx.iter().map(|(_, s)| s).collect();
    lines.sort();
    for l in &lines {
        println!("{l}");
    }
    let total: i32 = workers.into_iter().map(|w| w.join().unwrap()).sum();
    println!("{} results, {} jobs done of {}", lines.len(), total, count);
}
