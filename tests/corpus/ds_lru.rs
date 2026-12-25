use std::collections::HashMap;
use std::fmt::Debug;
use std::hash::Hash;

const NIL: usize = usize::MAX;

#[derive(Debug)]
struct Node<K, V> {
    key: K,
    value: V,
    prev: usize,
    next: usize,
}

struct LruCache<K, V> {
    capacity: usize,
    map: HashMap<K, usize>,
    nodes: Vec<Node<K, V>>,
    head: usize,
    tail: usize,
    stats: Stats,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct Stats {
    hits: u32,
    misses: u32,
    evictions: u32,
}

impl<K: Hash + Eq + Clone + Debug, V> LruCache<K, V> {
    fn with_capacity(capacity: usize) -> Self {
        assert!(capacity > 0, "capacity must be positive");
        LruCache { capacity, map: HashMap::with_capacity(capacity), nodes: Vec::with_capacity(capacity), head: NIL, tail: NIL, stats: Stats::default() }
    }

    fn detach(&mut self, i: usize) {
        let (prev, next) = (self.nodes[i].prev, self.nodes[i].next);
        if prev == NIL {
            self.head = next;
        } else {
            self.nodes[prev].next = next;
        }
        if next == NIL {
            self.tail = prev;
        } else {
            self.nodes[next].prev = prev;
        }
    }

    fn push_front(&mut self, i: usize) {
        self.nodes[i].prev = NIL;
        self.nodes[i].next = self.head;
        if self.head != NIL {
            self.nodes[self.head].prev = i;
        } else {
            self.tail = i;
        }
        self.head = i;
    }

    fn get(&mut self, key: &K) -> Option<&V> {
        let Some(&i) = self.map.get(key) else {
            self.stats.misses += 1;
            return None;
        };
        self.stats.hits += 1;
        self.detach(i);
        self.push_front(i);
        Some(&self.nodes[i].value)
    }

    fn get_mut(&mut self, key: &K) -> Option<&mut V> {
        let i = *self.map.get(key)?;
        self.detach(i);
        self.push_front(i);
        Some(&mut self.nodes[i].value)
    }

    fn put(&mut self, key: K, value: V) -> Option<(K, V)> {
        if let Some(&i) = self.map.get(&key) {
            let old = std::mem::replace(&mut self.nodes[i].value, value);
            self.detach(i);
            self.push_front(i);
            return Some((key, old));
        }
        if self.nodes.len() < self.capacity {
            self.nodes.push(Node { key: key.clone(), value, prev: NIL, next: NIL });
            let i = self.nodes.len() - 1;
            self.map.insert(key, i);
            self.push_front(i);
            return None;
        }
        let victim = self.tail;
        self.detach(victim);
        let old = std::mem::replace(&mut self.nodes[victim], Node { key: key.clone(), value, prev: NIL, next: NIL });
        self.map.remove(&old.key);
        self.map.insert(key, victim);
        self.push_front(victim);
        self.stats.evictions += 1;
        Some((old.key, old.value))
    }

    fn iter(&self) -> Iter<'_, K, V> {
        Iter { cache: self, at: self.head }
    }
}

struct Iter<'a, K, V> {
    cache: &'a LruCache<K, V>,
    at: usize,
}

impl<'a, K, V> Iterator for Iter<'a, K, V> {
    type Item = (&'a K, &'a V);
    fn next(&mut self) -> Option<Self::Item> {
        let node = self.cache.nodes.get(self.at)?;
        self.at = node.next;
        Some((&node.key, &node.value))
    }
}

fn collatz_len(n: u64, cache: &mut LruCache<u64, u32>) -> u32 {
    if n == 1 {
        return 1;
    }
    if let Some(&len) = cache.get(&n) {
        return len;
    }
    let len = 1 + collatz_len(if n % 2 == 0 { n / 2 } else { 3 * n + 1 }, cache);
    cache.put(n, len);
    len
}

fn main() {
    let mut cache: LruCache<String, i32> = LruCache::with_capacity(3);
    for (i, word) in "one two three one four two".split(' ').enumerate() {
        if cache.get(&word.to_string()).is_none() {
            if let Some((k, v)) = cache.put(word.to_string(), i as i32) {
                println!("evicted {k}={v}");
            }
        }
        println!("{word:<6}{:?}", cache.iter().collect::<Vec<_>>());
    }
    if let Some(v) = cache.get_mut(&"four".to_string()) {
        *v *= 100;
    }
    *cache.get_mut(&"one".to_owned()).unwrap() += 7;
    println!("{:?}", cache.iter().map(|(k, v)| format!("{k}:{v}")).collect::<Vec<_>>());
    println!("{:?}", cache.put("one".into(), -1));
    println!("{:?}", cache.stats);

    let mut memo = LruCache::with_capacity(50);
    let best = (1..200u64).max_by_key(|&n| collatz_len(n, &mut memo)).unwrap();
    println!("best {best} len {}", collatz_len(best, &mut memo));
    let Stats { hits, misses, .. } = memo.stats;
    println!("hits {hits} misses {misses} evictions {}", memo.stats.evictions);
}
