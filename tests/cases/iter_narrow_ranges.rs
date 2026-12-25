#[derive(Clone, Copy)]
struct Span {
    from: u16,
    to: u16,
}

impl Span {
    fn rows(&self) -> impl Iterator<Item = u16> + '_ {
        self.from.min(self.to)..=self.from.max(self.to)
    }
    fn cells(&self) -> impl Iterator<Item = (u16, u16)> + '_ {
        let cols = self.from..self.to;
        cols.flat_map(move |c| self.rows().map(move |r| (c, r)))
    }
}

fn letters(from: char, to: char) -> impl Iterator<Item = char> {
    from..=to
}

fn parse_all(items: &[&str]) -> Result<Vec<i32>, String> {
    let e = "bad";
    let all: Result<Vec<i32>, String> = items.iter().map(|s| s.parse::<i32>().map_err(|_| format!("{e} {s}"))).collect();
    all
}

fn main() {
    let s = Span { from: 2, to: 4 };
    println!("{:?} {:?}", s.rows().collect::<Vec<_>>(), s.cells().collect::<Vec<_>>());
    let high = Span { from: 32766, to: 32769 };
    println!("{:?} {}", high.rows().collect::<Vec<u16>>(), high.rows().map(u32::from).sum::<u32>());
    println!("{}", letters('p', 's').collect::<String>());
    println!("{:?}", (1..=3u16).map(|x| x * 2).collect::<Vec<u16>>());
    println!("{:?}", (-2..2i8).rev().filter(|x| x % 2 == 0).collect::<Vec<i8>>());
    for p in 65533..=65535u16 {
        print!("{p} ");
    }
    println!();
    println!("{:?} {:?}", parse_all(&["1", "2"]), parse_all(&["1", "x"]));
}
