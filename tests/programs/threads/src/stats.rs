use std::sync::atomic::{AtomicUsize, Ordering};
pub static HITS: AtomicUsize = AtomicUsize::new(0);
pub struct Stats {
    n: u64,
    sum: u64,
}
impl Stats {
    pub fn new() -> Self {
        Stats { n: 0, sum: 0 }
    }
    pub fn add(&mut self, v: u64) {
        self.n += 1;
        self.sum += v;
        HITS.fetch_add(1, Ordering::SeqCst);
    }
    pub fn show(&self) -> String {
        format!("{} {}", self.n, self.sum)
    }
}
