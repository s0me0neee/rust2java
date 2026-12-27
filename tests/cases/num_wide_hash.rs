fn fnv(s: &str) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}
struct Table {
    slots: Vec<Vec<(String, usize)>>,
    len: usize,
}
impl Table {
    fn new(n: usize) -> Self {
        Table {
            slots: vec![Vec::new(); n],
            len: 0,
        }
    }
    fn at(&self, k: &str) -> usize {
        (fnv(k) as usize) % self.slots.len()
    }
    fn put(&mut self, k: &str, v: usize) {
        let i = self.at(k);
        self.slots[i].push((k.to_string(), v));
        self.len += 1;
    }
    fn get(&self, k: &str) -> Option<usize> {
        self.slots[self.at(k)]
            .iter()
            .find(|(x, _)| x == k)
            .map(|(_, v)| *v)
    }
}
struct Lcg(usize);
impl Lcg {
    fn next(&mut self) -> usize {
        self.0 = (self.0 * 1_103_515_245 + 12_345) % (1 << 31);
        self.0
    }
    fn roll(&mut self, n: usize) -> usize {
        self.next() % n
    }
}
struct Small(usize);
impl Small {
    fn next(&mut self) -> usize {
        self.0 = (self.0 * 75 + 74) % 65_537;
        self.0
    }
}
fn main() {
    let mut t = Table::new(7);
    for (i, w) in ["a", "bb", "ccc", "dddd", "eeeee"].iter().enumerate() {
        t.put(w, i * 3_000_000_000);
    }
    println!(
        "{:?} {:?} {} {}",
        t.get("ccc"),
        t.get("zz"),
        t.len,
        t.at("eeeee")
    );
    let mut r = Lcg(42);
    let xs: Vec<usize> = (0..5).map(|_| r.next()).collect();
    println!("{xs:?} {}", r.roll(6));
    let names = ["x", "y", "z"];
    println!("{}", names[r.roll(3)]);
    let mut s = Small(1);
    println!("{} {} {}", s.next(), s.next(), names[s.next() % 3]);

    let bits = 1u64 << 40;
    let n = bits as usize;
    println!("{n} {}", n + 1);
    let mut seen = 0usize;
    for c in "hello".chars() {
        seen |= 1 << (c as usize + 20 - 'a' as usize);
    }
    println!("{seen} {}", seen & (1 << 31) != 0);
    let (rows, cols) = (3usize, 4usize);
    let grid = vec![0u8; rows * cols];
    for r in 0..rows {
        for c in 0..cols {
            if grid[r * cols + c] != 0 {
                println!("no");
            }
        }
    }
    let area = rows * cols;
    println!("{} {}", area, grid.len());
}
