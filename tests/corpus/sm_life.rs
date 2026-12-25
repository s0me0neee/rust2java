use std::fmt;
use std::ops::{Index, IndexMut};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
enum Cell {
    #[default]
    Dead,
    Alive { age: u8 },
}

#[derive(Clone, PartialEq, Eq)]
struct World<const W: usize, const H: usize> {
    cells: [[Cell; W]; H],
    generation: u32,
}

impl<const W: usize, const H: usize> Index<(usize, usize)> for World<W, H> {
    type Output = Cell;
    fn index(&self, (x, y): (usize, usize)) -> &Cell {
        &self.cells[y][x]
    }
}

impl<const W: usize, const H: usize> IndexMut<(usize, usize)> for World<W, H> {
    fn index_mut(&mut self, (x, y): (usize, usize)) -> &mut Cell {
        &mut self.cells[y][x]
    }
}

impl<const W: usize, const H: usize> World<W, H> {
    fn parse(picture: &str) -> Self {
        let mut world = World { cells: [[Cell::Dead; W]; H], generation: 0 };
        for (y, row) in picture.lines().enumerate().take(H) {
            for (x, c) in row.chars().enumerate().take(W) {
                if c == '#' {
                    world[(x, y)] = Cell::Alive { age: 0 };
                }
            }
        }
        world
    }

    fn neighbours(&self, x: usize, y: usize) -> usize {
        let mut n = 0;
        for dy in [H - 1, 0, 1] {
            for dx in [W - 1, 0, 1] {
                if (dx, dy) != (0, 0) && self[((x + dx) % W, (y + dy) % H)] != Cell::Dead {
                    n += 1;
                }
            }
        }
        n
    }

    fn step(&self) -> Self {
        let mut next = self.clone();
        next.generation += 1;
        for y in 0..H {
            for x in 0..W {
                next[(x, y)] = match (self[(x, y)], self.neighbours(x, y)) {
                    (Cell::Alive { age }, 2 | 3) => Cell::Alive { age: age.saturating_add(1) },
                    (Cell::Dead, 3) => Cell::Alive { age: 0 },
                    _ => Cell::Dead,
                };
            }
        }
        next
    }

    fn population(&self) -> usize {
        self.cells.iter().flatten().filter(|c| matches!(c, Cell::Alive { .. })).count()
    }

    fn oldest(&self) -> Option<u8> {
        self.cells
            .iter()
            .flat_map(|row| row.iter())
            .filter_map(|c| match c {
                Cell::Alive { age } => Some(*age),
                Cell::Dead => None,
            })
            .max()
    }
}

impl<const W: usize, const H: usize> fmt::Display for World<W, H> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "gen {} ({W}x{H})", self.generation)?;
        for row in &self.cells {
            let line: String = row
                .iter()
                .map(|c| match c {
                    Cell::Dead => '.',
                    Cell::Alive { age: 0 } => 'o',
                    Cell::Alive { age: 1..=3 } => 'O',
                    Cell::Alive { .. } => '@',
                })
                .collect();
            writeln!(f, "{line}")?;
        }
        Ok(())
    }
}

fn main() {
    let mut glider: World<8, 6> = World::parse(".#......\n..#.....\n###.....");
    let start = glider.clone();
    for _ in 0..4 {
        glider = glider.step();
    }
    print!("{glider}");
    println!("pop {} oldest {:?}", glider.population(), glider.oldest());

    let mut block = World::<5, 5>::parse(".....\n.##..\n.##..");
    while block.oldest() < Some(5) {
        block = block.step();
    }
    print!("{block}");
    println!("moved: {}", glider.cells != start.cells);

    let mut seen: Vec<[[Cell; 5]; 5]> = Vec::new();
    let mut blinker = World::<5, 5>::parse(".....\n..#..\n..#..\n..#..");
    let shape = |w: &World<5, 5>| w.cells.map(|r| r.map(|c| if c == Cell::Dead { c } else { Cell::Alive { age: 0 } }));
    let period = loop {
        let now = shape(&blinker);
        if let Some(i) = seen.iter().position(|s| *s == now) {
            break seen.len() - i;
        }
        seen.push(now);
        blinker = blinker.step();
    };
    println!("blinker period {period}, default {:?}", Cell::default());
}
