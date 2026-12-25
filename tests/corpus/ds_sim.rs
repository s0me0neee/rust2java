// Queue simulation with a hand-written PRNG and statistics.
use std::collections::{BTreeMap, VecDeque};
use std::fmt::Display;

struct Rng {
    state: [u64; 2],
}

impl Rng {
    fn seeded(seed: u64) -> Rng {
        let mut s = seed;
        let mut split = || {
            s = s.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = s;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^ (z >> 31)
        };
        Rng { state: [split(), split()] }
    }

    fn next_u64(&mut self) -> u64 {
        let [s0, mut s1] = self.state;
        let result = s0.wrapping_add(s1);
        s1 ^= s0;
        self.state = [s0.rotate_left(24) ^ s1 ^ (s1 << 16), s1.rotate_left(37)];
        result
    }

    fn unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }

    fn below(&mut self, n: u32) -> u32 {
        ((self.next_u64() >> 32) * n as u64 >> 32) as u32
    }

    fn range(&mut self, r: std::ops::RangeInclusive<i32>) -> i32 {
        r.start() + self.below((r.end() - r.start() + 1) as u32) as i32
    }

    fn shuffle<T>(&mut self, items: &mut [T]) {
        for i in (1..items.len()).rev() {
            let j = self.below(i as u32 + 1) as usize;
            items.swap(i, j);
        }
    }

    fn choose<'a, T>(&mut self, items: &'a [T]) -> Option<&'a T> {
        if items.is_empty() { None } else { items.get(self.below(items.len() as u32) as usize) }
    }

    fn weighted<K: Copy>(&mut self, table: &[(K, u32)]) -> K {
        let total: u32 = table.iter().map(|(_, w)| w).sum();
        let mut roll = self.below(total);
        for &(k, w) in table {
            if roll < w {
                return k;
            }
            roll -= w;
        }
        unreachable!()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Quick,
    Normal,
    Fussy,
}

struct Customer {
    id: usize,
    arrived: u32,
    kind: Kind,
    work: u32,
}

#[derive(Default)]
struct Teller {
    current: Option<(Customer, u32)>,
    served: Vec<usize>,
    busy: u32,
}

struct Stats(Vec<f64>);

impl Stats {
    fn mean(&self) -> f64 {
        self.0.iter().sum::<f64>() / self.0.len() as f64
    }
    fn stddev(&self) -> f64 {
        let m = self.mean();
        (self.0.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (self.0.len() - 1) as f64).sqrt()
    }
    fn median(&mut self) -> f64 {
        self.0.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let mid = self.0.len() / 2;
        if self.0.len() % 2 == 0 { (self.0[mid - 1] + self.0[mid]) / 2.0 } else { self.0[mid] }
    }
}

fn bar<T: Into<f64> + Display + Copy>(label: &str, value: T, max: f64) {
    let width = (value.into() / max * 30.0).round() as usize;
    println!("{label:>7} |{:<30}| {value}", "#".repeat(width));
}

fn simulate(seed: u64, tellers: usize, minutes: u32) -> (Vec<Teller>, BTreeMap<Kind, Stats>, usize) {
    let mut rng = Rng::seeded(seed);
    let mut queue: VecDeque<Customer> = VecDeque::new();
    let mut desks: Vec<Teller> = (0..tellers).map(|_| Teller::default()).collect();
    let mut waits: BTreeMap<Kind, Stats> = BTreeMap::new();
    let mut next_id = 0;
    let mut longest = 0;
    for now in 0..minutes {
        if rng.unit() < 0.55 {
            let kind = rng.weighted(&[(Kind::Quick, 5), (Kind::Normal, 4), (Kind::Fussy, 1)]);
            let work = match kind {
                Kind::Quick => rng.range(1..=2) as u32,
                Kind::Normal => rng.range(3..=6) as u32,
                Kind::Fussy => 10 + rng.below(6),
            };
            queue.push_back(Customer { id: next_id, arrived: now, kind, work });
            next_id += 1;
        }
        longest = longest.max(queue.len());
        for desk in &mut desks {
            if let Some((customer, left)) = &mut desk.current {
                desk.busy += 1;
                *left -= 1;
                if *left == 0 {
                    desk.served.push(customer.id);
                    desk.current = None;
                }
            }
            if desk.current.is_none() {
                if let Some(c) = queue.pop_front() {
                    waits.entry(c.kind).or_insert_with(|| Stats(vec![])).0.push((now - c.arrived) as f64);
                    let work = c.work;
                    desk.current = Some((c, work));
                }
            }
        }
    }
    (desks, waits, longest)
}

fn main() {
    let mut rng = Rng::seeded(42);
    println!("{:016x} {}", rng.next_u64(), rng.next_u64());
    println!("{:.6} {:.6}", rng.unit(), rng.unit());
    let mut deck: Vec<u8> = (1..=10).collect();
    rng.shuffle(&mut deck);
    println!("{deck:?} {:?} {:?}", rng.choose(&deck), rng.choose::<u8>(&[]));
    let rolls = (0..6000).fold([0u32; 6], |mut acc, _| {
        acc[rng.range(1..=6) as usize - 1] += 1;
        acc
    });
    for (face, n) in rolls.iter().enumerate() {
        bar(&format!("{}", face + 1), *n, 1100.0);
    }
    for tellers in 2..=3 {
        let (desks, mut waits, longest) = simulate(7, tellers, 480);
        println!("{tellers} tellers, longest queue {longest}");
        for (i, d) in desks.iter().enumerate() {
            println!("  desk {i}: served {:>3}, busy {:>5.1}%, last {:?}", d.served.len(), d.busy as f64 / 4.8, d.served.last());
        }
        for (kind, stats) in waits.iter_mut() {
            println!("  {kind:?}: n={} mean {:.2} sd {:.2} median {}", stats.0.len(), stats.mean(), stats.stddev(), stats.median());
        }
    }
}
