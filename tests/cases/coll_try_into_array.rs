#[derive(Debug, Clone, Copy, PartialEq)]
enum Tile {
    Empty,
    Wall(u8),
}

const W: usize = 3;

struct Reader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let end = self.pos + n;
        let part = self.buf.get(self.pos..end).ok_or_else(|| format!("eof at {}", self.pos))?;
        self.pos = end;
        Ok(part)
    }
    fn word(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().map_err(|_| "size".to_string())?))
    }
}

fn head(v: &[i32]) -> Option<[i32; 2]> {
    v.get(..2)?.try_into().ok()
}

fn sum3(v: &[i32]) -> i32 {
    let r: Result<[i32; 3], _> = v.try_into();
    match r {
        Ok([a, b, c]) => a * 100 + b * 10 + c,
        Err(_) => -1,
    }
}

fn main() {
    let mut r = Reader { buf: &[1, 2, 0, 0, 9], pos: 0 };
    println!("{:?} {:?}", r.word(), r.word());
    println!("{:?} {:?}", head(&[1, 2, 3]), head(&[1]));
    println!("{} {}", sum3(&[1, 2, 3]), sum3(&[1, 2]));
    let v = vec![1, 2, 3, 4];
    let mut a: [i32; 2] = v[..2].try_into().unwrap();
    a[0] = 99;
    println!("{a:?} {v:?}");
    let at = 1;
    println!("{}", u32::from_le_bytes([1u8, 2, 3, 4, 5][at..at + 4].try_into().unwrap()));
    let whole: [i32; 4] = v.as_slice().try_into().expect("four");
    println!("{whole:?} {}", whole.len());
    let mut grid = [[Tile::Empty; W]; 2];
    grid[1][2] = Tile::Wall(7);
    let row = vec![Tile::Wall(1); 2];
    println!("{grid:?} {row:?}");
}
