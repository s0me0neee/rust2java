#![allow(arithmetic_overflow, overflowing_literals)]
struct Ring {
    buf: Vec<i32>,
    head: usize,
    tail: usize,
}
impl Ring {
    fn push(&mut self, x: i32) {
        let m = self.buf.len() - 1;
        self.buf[self.head & m] = x;
        self.head = self.head.wrapping_add(1);
    }
    fn pop(&mut self) -> Option<i32> {
        if self.head == self.tail {
            return None;
        }
        let m = self.buf.len() - 1;
        let x = self.buf[self.tail & m];
        self.tail = self.tail.wrapping_add(1);
        Some(x)
    }
    fn len(&self) -> usize {
        self.head.wrapping_sub(self.tail)
    }
}
const NONE: usize = usize::MAX;
struct Node {
    next: usize,
    val: i32,
}
fn main() {
    let mut r = Ring {
        buf: vec![0; 4],
        head: usize::MAX - 1,
        tail: usize::MAX - 1,
    };
    for i in 0..3 {
        r.push(i * 10);
    }
    println!("{} {:?} {:?} {}", r.len(), r.pop(), r.pop(), r.len());
    let l = vec![
        Node { next: 2, val: 1 },
        Node { next: NONE, val: 3 },
        Node { next: 1, val: 2 },
    ];
    let mut at = 0;
    while at != NONE {
        print!("{} ", l[at].val);
        at = l[at].next;
    }
    println!();
    let mut dist = vec![usize::MAX; 4];
    dist[0] = 0;
    for i in 1..3 {
        dist[i] = dist[i - 1].saturating_add(5);
    }
    println!("{:?} {}", &dist[..3], dist[3] == usize::MAX);
    println!("{:?}", dist.iter().filter(|d| **d != usize::MAX).max());
    let a = 13usize;
    println!("{} {} {}", a & !3, (a + 7) & !7, !a & 0xF);
    println!(
        "{} {:?} {:?}",
        usize::MAX,
        0usize.checked_sub(1),
        usize::MAX.checked_add(1)
    );
    println!("{:?}", 5usize.overflowing_sub(6));
    println!("{}", -1i32 as usize);
    println!("{}", (-1i64) as usize as u64);
    println!("{}", usize::MAX as f64);
    let mut best = usize::MAX;
    for x in [7usize, 3, 9] {
        if x < best {
            best = x;
        }
    }
    println!("{best}");
    println!("{}", (usize::MAX / 2) + 1);
    println!("{}", isize::MAX);
    println!("{}", isize::MIN);
}
