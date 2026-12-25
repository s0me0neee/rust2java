struct Rng(u32);

impl Rng {
    fn next(&mut self) -> u32 {
        self.0 = (self.0 * 75 + 74) % 65537;
        self.0
    }
}

struct Buf {
    data: Vec<i32>,
    at: usize,
    grid: Vec<Vec<i64>>,
}

impl Buf {
    fn slot(&mut self) -> usize {
        self.at += 1;
        self.at - 1
    }
    fn put(&mut self, v: i32) {
        let i = self.slot();
        self.data[i] = v;
    }
    fn bump(&mut self, v: i32) -> i32 {
        self.at += 1;
        v * self.at as i32
    }
    fn mix(&mut self) {
        self.data[self.at] = self.at as i32;
        let v = self.bump(3);
        self.data[self.at] += v;
    }
}

fn step(i: &mut usize) -> usize {
    *i += 1;
    *i
}

fn add(x: &mut usize, by: usize) {
    *x += by;
}

fn main() {
    let mut rng = Rng(7);
    let mut hist = vec![0; 6];
    let mut arr = [0u8; 4];
    let mut names = vec![String::new(); 3];
    let mut grid = vec![vec![0i64; 3]; 3];
    for _ in 0..20 {
        hist[rng.next() as usize % 6] += 1;
        arr[rng.next() as usize % 4] += 2;
        names[rng.next() as usize % 3].push('x');
        names[rng.next() as usize % 3] += "y";
        grid[rng.next() as usize % 3][rng.next() as usize % 3] -= 1;
        grid[rng.next() as usize % 3][1] = rng.next() as i64 % 10;
    }
    println!("{hist:?} {arr:?} {names:?} {grid:?}");
    let mut b = Buf { data: vec![0; 8], at: 0, grid: vec![vec![0; 2]; 2] };
    b.put(5);
    b.put(6);
    b.mix();
    let s = b.slot();
    b.grid[s % 2][0] += 4;
    println!("{:?} {} {:?}", b.data, b.at, b.grid);
    let mut i = 0;
    let mut v = vec![0; 6];
    v[i] = step(&mut i);
    v[step(&mut i)] = i + 10;
    v[step(&mut i)] += 7;
    v[i + 1] = step(&mut i) * 2;
    println!("{v:?} {i}");
    let mut stack = vec![1, 2, 3];
    let mut total = vec![0; 4];
    while !stack.is_empty() {
        total[stack.pop().unwrap()] += stack.len();
    }
    println!("{total:?}");
    let mut pairs = vec![(0, 'a'); 3];
    let mut opts: Vec<Option<i32>> = vec![None; 4];
    let mut lists: Vec<Vec<u32>> = vec![vec![]; 3];
    let mut k = 0;
    pairs[step(&mut k)].0 = 4;
    pairs[step(&mut k)].0 += 5;
    k = 0;
    opts[step(&mut k)] = Some(1);
    println!("{:?}", opts[step(&mut k)].get_or_insert(8));
    println!("{:?} {k}", opts[step(&mut k)].replace(9));
    k = 0;
    lists[step(&mut k)].push(5);
    lists[step(&mut k)].extend([6, 7]);
    add(&mut v[step(&mut k)], 100);
    std::mem::swap(&mut k, &mut i);
    let old = std::mem::replace(&mut v[step(&mut i)], 99);
    println!("{pairs:?} {opts:?} {lists:?} {v:?} {k} {i} {old}");
    let mut w = vec![3, 1, 2];
    println!("{w:?} {}", w.pop().unwrap());
    println!("{} {w:?}", w.len());
}
