struct Rect {
    w: usize,
    h: usize,
}
impl Rect {
    fn area(&self) -> usize {
        self.w * self.h
    }
    fn index(&self, r: usize, c: usize) -> usize {
        r * self.w + c
    }
}
fn main() {
    let r = Rect {
        w: 100_000,
        h: 90_000,
    };
    println!("{} {}", r.area(), r.w * r.h);
    let grid = vec![7; 12];
    let small = Rect { w: 4, h: 3 };
    println!("{}", grid[small.index(2, 3)] + small.area());
    let n = 70_000usize;
    println!("{} {}", n * (n - 1) / 2, (n * n) % 1_000);
    println!(
        "{}",
        if n * n > 4_000_000_000 {
            "big"
        } else {
            "small"
        }
    );
    let total = r.area() + small.area();
    println!("{total} {}", total % grid.len());
    println!("{}", grid[total % grid.len()]);
}
