use std::fmt;

#[derive(Clone, Copy)]
struct Board {
    cells: [[u8; 9]; 9],
    rows: [u16; 9],
    cols: [u16; 9],
    boxes: [u16; 9],
}

#[derive(Debug, PartialEq)]
enum Problem {
    BadSize(usize),
    BadCell(char),
    Conflict { row: usize, col: usize, digit: u8 },
}

impl TryFrom<&str> for Board {
    type Error = Problem;

    fn try_from(text: &str) -> Result<Self, Problem> {
        let chars: Vec<char> = text.chars().filter(|c| !c.is_whitespace()).collect();
        if chars.len() != 81 {
            return Err(Problem::BadSize(chars.len()));
        }
        let mut board = Board { cells: [[0; 9]; 9], rows: [0; 9], cols: [0; 9], boxes: [0; 9] };
        for (i, c) in chars.into_iter().enumerate() {
            let (row, col) = (i / 9, i % 9);
            match c {
                '.' | '0' => continue,
                '1'..='9' => {
                    let digit = c as u8 - b'0';
                    if board.candidates(row, col) & 1 << digit == 0 {
                        return Err(Problem::Conflict { row, col, digit });
                    }
                    board.set(row, col, digit);
                }
                _ => return Err(Problem::BadCell(c)),
            }
        }
        Ok(board)
    }
}

impl Board {
    fn box_of(row: usize, col: usize) -> usize {
        row / 3 * 3 + col / 3
    }

    fn candidates(&self, row: usize, col: usize) -> u16 {
        !(self.rows[row] | self.cols[col] | self.boxes[Self::box_of(row, col)]) & 0b11_1111_1110
    }

    fn toggle(&mut self, row: usize, col: usize, digit: u8) {
        let bit = 1u16 << digit;
        self.rows[row] ^= bit;
        self.cols[col] ^= bit;
        self.boxes[Self::box_of(row, col)] ^= bit;
    }

    fn set(&mut self, row: usize, col: usize, digit: u8) {
        self.cells[row][col] = digit;
        self.toggle(row, col, digit);
    }

    fn clear(&mut self, row: usize, col: usize) {
        let digit = std::mem::take(&mut self.cells[row][col]);
        self.toggle(row, col, digit);
    }

    fn most_constrained(&self) -> Option<(usize, usize, u16)> {
        let mut best: Option<(usize, usize, u16)> = None;
        for row in 0..9 {
            for col in 0..9 {
                if self.cells[row][col] != 0 {
                    continue;
                }
                let mask = self.candidates(row, col);
                if best.map_or(true, |(_, _, m)| mask.count_ones() < m.count_ones()) {
                    best = Some((row, col, mask));
                }
            }
        }
        best
    }

    fn solve(&mut self, guesses: &mut u32) -> bool {
        let Some((row, col, mut mask)) = self.most_constrained() else {
            return true;
        };
        while mask != 0 {
            let digit = mask.trailing_zeros() as u8;
            mask &= mask - 1;
            *guesses += 1;
            self.set(row, col, digit);
            if self.solve(guesses) {
                return true;
            }
            self.clear(row, col);
        }
        false
    }

    fn count_solutions(&mut self, limit: usize) -> usize {
        match self.most_constrained() {
            None => 1,
            Some((row, col, mask)) => {
                let mut total = 0;
                for digit in (1..=9u8).filter(|d| mask >> d & 1 == 1) {
                    self.set(row, col, digit);
                    total += self.count_solutions(limit - total);
                    self.clear(row, col);
                    if total >= limit {
                        break;
                    }
                }
                total
            }
        }
    }

    fn is_valid(&self) -> bool {
        const FULL: u16 = 0b1111111110;
        [self.rows, self.cols, self.boxes].iter().flatten().all(|&m| m == FULL)
    }
}

impl fmt::Display for Board {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (r, row) in self.cells.iter().enumerate() {
            if r > 0 && r % 3 == 0 {
                writeln!(f, "------+-------+------")?;
            }
            let groups: Vec<String> = row
                .chunks(3)
                .map(|g| g.iter().map(|&d| if d == 0 { ".".to_string() } else { d.to_string() }).collect::<Vec<_>>().join(" "))
                .collect();
            writeln!(f, "{}", groups.join(" | "))?;
        }
        Ok(())
    }
}

const PUZZLE: &str = "
53..7....
6..195...
.98....6.
8...6...3
4..8.3..1
7...2...6
.6....28.
...419..5
....8..79";

fn main() {
    let puzzle = Board::try_from(PUZZLE).unwrap_or_else(|e| panic!("bad puzzle: {e:?}"));
    let mut solved = puzzle;
    let mut guesses = 0;
    println!("solved {}", solved.solve(&mut guesses));
    print!("{solved}");
    println!("guesses {guesses} valid {} was {}", solved.is_valid(), puzzle.is_valid());
    let blanks = puzzle.cells.iter().flatten().filter(|&&c| c == 0).count();
    println!("blanks {blanks} solutions {}", puzzle.clone().count_solutions(10));
    let mut sparse = puzzle;
    for i in 0..9 {
        for j in 0..3 {
            if sparse.cells[i][j] != 0 {
                sparse.clear(i, j);
            }
        }
    }
    println!("sparse has at least {} solutions", sparse.count_solutions(5));
    for bad in ["12", &"x".repeat(81), &format!("55{}", ".".repeat(79))] {
        println!("{:?}", Board::try_from(bad).err());
    }
}
