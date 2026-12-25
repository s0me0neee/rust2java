mod pool;
mod stats;
use std::sync::{Arc, Mutex};
use std::thread;
fn main() {
    let st = Arc::new(Mutex::new(stats::Stats::new()));
    let hs: Vec<_> = (0..4)
        .map(|i| {
            let st = Arc::clone(&st);
            thread::spawn(move || {
                for k in 0..500 {
                    st.lock().unwrap().add(i * k);
                }
            })
        })
        .collect();
    for h in hs {
        h.join().unwrap();
    }
    println!("{}", st.lock().unwrap().show());
    println!("{:?}", pool::run(3, 40));
    println!("{}", stats::HITS.load(std::sync::atomic::Ordering::SeqCst));
}
