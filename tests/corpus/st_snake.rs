use std::collections::{HashSet, VecDeque};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Pos {
    x: i32,
    y: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Dir {
    Up,
    Down,
    Left,
    Right,
}

impl Dir {
    fn delta(self) -> (i32, i32) {
        match self {
            Dir::Up => (0, -1),
            Dir::Down => (0, 1),
            Dir::Left => (-1, 0),
            Dir::Right => (1, 0),
        }
    }

    fn opposite(self) -> Dir {
        match self {
            Dir::Up => Dir::Down,
            Dir::Down => Dir::Up,
            Dir::Left => Dir::Right,
            Dir::Right => Dir::Left,
        }
    }
}

impl TryFrom<char> for Dir {
    type Error = char;
    fn try_from(c: char) -> Result<Self, Self::Error> {
        Ok(match c.to_ascii_lowercase() {
            'u' => Dir::Up,
            'd' => Dir::Down,
            'l' => Dir::Left,
            'r' => Dir::Right,
            _ => return Err(c),
        })
    }
}

#[derive(Debug, PartialEq)]
enum Status {
    Running,
    Dead { reason: &'static str, score: usize },
}

struct Lfsr(u16);

impl Iterator for Lfsr {
    type Item = u16;
    fn next(&mut self) -> Option<u16> {
        let bit = (self.0 ^ (self.0 >> 2) ^ (self.0 >> 3) ^ (self.0 >> 5)) & 1;
        self.0 = (self.0 >> 1) | (bit << 15);
        Some(self.0)
    }
}

struct Game {
    width: i32,
    height: i32,
    body: VecDeque<Pos>,
    occupied: HashSet<Pos>,
    dir: Dir,
    food: Pos,
    rng: Lfsr,
    score: usize,
}

impl Game {
    fn new(width: i32, height: i32) -> Game {
        let head = Pos { x: width / 2, y: height / 2 };
        let mut game = Game {
            width,
            height,
            body: VecDeque::from([head]),
            occupied: HashSet::from([head]),
            dir: Dir::Right,
            food: head,
            rng: Lfsr(0xACE1),
            score: 0,
        };
        game.food = game.place_food();
        game
    }

    fn place_food(&mut self) -> Pos {
        loop {
            let (a, b) = (self.rng.next().unwrap(), self.rng.next().unwrap());
            let p = Pos { x: a as i32 % self.width, y: b as i32 % self.height };
            if !self.occupied.contains(&p) {
                return p;
            }
        }
    }

    fn turn(&mut self, dir: Dir) {
        if self.body.len() == 1 || dir != self.dir.opposite() {
            self.dir = dir;
        }
    }

    fn step(&mut self) -> Status {
        let (dx, dy) = self.dir.delta();
        let head = *self.body.front().expect("never empty");
        let next = Pos { x: head.x + dx, y: head.y + dy };
        if !(0..self.width).contains(&next.x) || !(0..self.height).contains(&next.y) {
            return Status::Dead { reason: "wall", score: self.score };
        }
        let grows = next == self.food;
        if !grows {
            if let Some(tail) = self.body.pop_back() {
                self.occupied.remove(&tail);
            }
        }
        if !self.occupied.insert(next) {
            return Status::Dead { reason: "self", score: self.score };
        }
        self.body.push_front(next);
        if grows {
            self.score += 10;
            self.food = self.place_food();
        }
        Status::Running
    }

    fn render(&self) -> String {
        let mut rows = vec![vec!['.'; self.width as usize]; self.height as usize];
        rows[self.food.y as usize][self.food.x as usize] = '*';
        for (i, p) in self.body.iter().enumerate() {
            rows[p.y as usize][p.x as usize] = if i == 0 { '@' } else { 'o' };
        }
        rows.into_iter().map(|r| r.into_iter().collect::<String>()).collect::<Vec<_>>().join("\n")
    }

    fn steer(&self) -> Dir {
        let head = self.body[0];
        if self.food.x > head.x {
            Dir::Right
        } else if self.food.x < head.x {
            Dir::Left
        } else if self.food.y > head.y {
            Dir::Down
        } else {
            Dir::Up
        }
    }
}

fn main() {
    let mut game = Game::new(8, 6);
    let mut moves = 0;
    let end = loop {
        let want = game.steer();
        game.turn(want);
        match game.step() {
            Status::Running => moves += 1,
            dead => break dead,
        }
        if moves % 15 == 0 {
            println!("move {moves}, len {}, food {:?}\n{}", game.body.len(), game.food, game.render());
        }
        if moves == 60 {
            break Status::Running;
        }
    };
    println!("{end:?} after {moves} moves");
    let mut manual = Game::new(5, 5);
    for c in "rRdxllu".chars() {
        match Dir::try_from(c) {
            Ok(d) => manual.turn(d),
            Err(bad) => {
                println!("ignored {bad:?}");
                continue;
            }
        }
        if let Status::Dead { reason, .. } = manual.step() {
            println!("hit {reason} at {c}");
            break;
        }
    }
    println!("{:?} {}", manual.body, manual.score);
}
