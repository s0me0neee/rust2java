use std::cell::Cell;
use std::collections::HashMap;
use std::fmt::Debug;
use std::hash::Hash;

trait Policy<K> {
    fn touch(&mut self, key: &K);
    fn insert(&mut self, key: K);
    fn evict(&mut self) -> Option<K>;
}

#[derive(Default)]
struct Fifo<K> {
    order: Vec<K>,
}

struct Lru<K> {
    order: Vec<K>,
}

struct Lfu<K> {
    uses: HashMap<K, u32>,
    order: Vec<K>,
}

impl<K> Policy<K> for Fifo<K> {
    fn touch(&mut self, _key: &K) {}
    fn insert(&mut self, key: K) {
        self.order.push(key);
    }
    fn evict(&mut self) -> Option<K> {
        (!self.order.is_empty()).then(|| self.order.remove(0))
    }
}

impl<K: PartialEq> Policy<K> for Lru<K> {
    fn touch(&mut self, key: &K) {
        if let Some(i) = self.order.iter().position(|k| k == key) {
            let k = self.order.remove(i);
            self.order.push(k);
        }
    }
    fn insert(&mut self, key: K) {
        self.order.push(key);
    }
    fn evict(&mut self) -> Option<K> {
        if self.order.is_empty() {
            None
        } else {
            Some(self.order.remove(0))
        }
    }
}

impl<K: Eq + Hash + Clone> Policy<K> for Lfu<K> {
    fn touch(&mut self, key: &K) {
        if let Some(n) = self.uses.get_mut(key) {
            *n += 1;
        }
    }
    fn insert(&mut self, key: K) {
        self.uses.insert(key.clone(), 1);
        self.order.push(key);
    }
    fn evict(&mut self) -> Option<K> {
        let (i, _) = self.order.iter().enumerate().min_by_key(|(_, k)| self.uses[*k])?;
        let key = self.order.remove(i);
        self.uses.remove(&key);
        Some(key)
    }
}

struct Cache<K, V, P> {
    capacity: usize,
    values: HashMap<K, V>,
    policy: P,
    hits: Cell<u32>,
    misses: Cell<u32>,
}

impl<K, V, P> Cache<K, V, P>
where
    K: Eq + Hash + Clone + Debug,
    V: Clone,
    P: Policy<K>,
{
    fn new(capacity: usize, policy: P) -> Self {
        Self { capacity, values: HashMap::with_capacity(capacity), policy, hits: Cell::new(0), misses: Cell::new(0) }
    }

    fn get_or_compute<F>(&mut self, key: K, compute: F) -> V
    where
        F: FnOnce(&K) -> V,
    {
        if let Some(v) = self.values.get(&key) {
            self.hits.set(self.hits.get() + 1);
            self.policy.touch(&key);
            return v.clone();
        }
        self.misses.set(self.misses.get() + 1);
        if self.values.len() == self.capacity {
            if let Some(old) = self.policy.evict() {
                self.values.remove(&old);
            }
        }
        let v = compute(&key);
        self.policy.insert(key.clone());
        self.values.insert(key, v.clone());
        v
    }

    fn hit_rate(&self) -> f64 {
        let total = self.hits.get() + self.misses.get();
        if total == 0 { 0.0 } else { self.hits.get() as f64 / total as f64 }
    }

    fn keys(&self) -> Vec<K>
    where
        K: Ord,
    {
        let mut ks: Vec<K> = self.values.keys().cloned().collect();
        ks.sort();
        ks
    }
}

struct Memo<A, R> {
    f: fn(&mut Memo<A, R>, A) -> R,
    seen: HashMap<A, R>,
}

impl<A: Eq + Hash + Copy, R: Copy> Memo<A, R> {
    fn call(&mut self, a: A) -> R {
        if let Some(r) = self.seen.get(&a) {
            return *r;
        }
        let r = (self.f)(self, a);
        self.seen.insert(a, r);
        r
    }
}

fn exercise<P: Policy<String>>(label: &str, policy: P) {
    let mut cache = Cache::new(2, policy);
    let mut computed = Vec::new();
    for word in "one two one three one two two four one".split(' ') {
        let len = cache.get_or_compute(word.to_string(), |k| {
            computed.push(k.clone());
            k.len()
        });
        debug_assert_eq!(len, word.len());
    }
    println!("{label}: computed {computed:?}, kept {:?}, hit rate {:.0}%", cache.keys(), cache.hit_rate() * 100.0);
}

fn main() {
    exercise("fifo", Fifo::default());
    exercise("lru", Lru { order: vec![] });
    exercise("lfu", Lfu { uses: HashMap::new(), order: Vec::new() });
    let mut fib = Memo { f: |m, n: u64| if n < 2 { n } else { m.call(n - 1) + m.call(n - 2) }, seen: HashMap::new() };
    println!("{} with {} entries", fib.call(80), fib.seen.len());
    let mut paths = Memo {
        f: |m, (r, c): (u32, u32)| if r == 0 || c == 0 { 1u64 } else { m.call((r - 1, c)) + m.call((r, c - 1)) },
        seen: HashMap::new(),
    };
    println!("{}", paths.call((16, 16)));
}
