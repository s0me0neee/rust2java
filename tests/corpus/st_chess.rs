use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Color {
    White,
    Black,
}

impl std::ops::Not for Color {
    type Output = Color;
    fn not(self) -> Color {
        match self {
            Color::White => Color::Black,
            Color::Black => Color::White,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Pawn,
    Knight,
    Bishop,
    Rook,
    Queen,
    King,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Piece {
    color: Color,
    kind: Kind,
}

impl Piece {
    fn from_char(c: char) -> Option<Piece> {
        let kind = match c.to_ascii_lowercase() {
            'p' => Kind::Pawn,
            'n' => Kind::Knight,
            'b' => Kind::Bishop,
            'r' => Kind::Rook,
            'q' => Kind::Queen,
            'k' => Kind::King,
            _ => return None,
        };
        let color = if c.is_uppercase() { Color::White } else { Color::Black };
        Some(Piece { color, kind })
    }

    fn symbol(self) -> char {
        let c = match self.kind {
            Kind::Pawn => 'p',
            Kind::Knight => 'n',
            Kind::Bishop => 'b',
            Kind::Rook => 'r',
            Kind::Queen => 'q',
            Kind::King => 'k',
        };
        if self.color == Color::White { c.to_ascii_uppercase() } else { c }
    }
}

type Square = (usize, usize);

#[derive(Clone)]
struct Board {
    squares: [[Option<Piece>; 8]; 8],
    turn: Color,
}

const DIAGONAL: [(i32, i32); 4] = [(1, 1), (1, -1), (-1, 1), (-1, -1)];
const STRAIGHT: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
const JUMPS: [(i32, i32); 8] = [(1, 2), (2, 1), (-1, 2), (-2, 1), (1, -2), (2, -1), (-1, -2), (-2, -1)];

fn name((row, col): Square) -> String {
    format!("{}{}", (b'a' + col as u8) as char, 8 - row)
}

fn offset((row, col): Square, (dr, dc): (i32, i32)) -> Option<Square> {
    let r = row as i32 + dr;
    let c = col as i32 + dc;
    ((0..8).contains(&r) && (0..8).contains(&c)).then_some((r as usize, c as usize))
}

impl Board {
    fn from_fen(fen: &str) -> Result<Board, String> {
        let mut squares = [[None; 8]; 8];
        let (layout, turn) = fen.split_once(' ').ok_or("missing side to move")?;
        for (r, row) in layout.split('/').enumerate() {
            let mut c = 0;
            for ch in row.chars() {
                if let Some(d) = ch.to_digit(10) {
                    c += d as usize;
                } else {
                    let piece = Piece::from_char(ch).ok_or_else(|| format!("bad piece {ch:?}"))?;
                    *squares.get_mut(r).and_then(|row| row.get_mut(c)).ok_or("row too long")? = Some(piece);
                    c += 1;
                }
            }
            if c != 8 {
                return Err(format!("row {} has {c} squares", r + 1));
            }
        }
        let turn = match turn {
            "w" => Color::White,
            "b" => Color::Black,
            t => return Err(format!("bad side {t}")),
        };
        Ok(Board { squares, turn })
    }

    fn at(&self, (r, c): Square) -> Option<Piece> {
        self.squares[r][c]
    }

    fn slide(&self, from: Square, dirs: &[(i32, i32)], reach: usize, out: &mut Vec<Square>) {
        let me = self.at(from).map(|p| p.color);
        for &dir in dirs {
            let mut cur = from;
            for _ in 0..reach {
                let Some(next) = offset(cur, dir) else { break };
                match self.at(next) {
                    None => out.push(next),
                    Some(p) => {
                        if Some(p.color) != me {
                            out.push(next);
                        }
                        break;
                    }
                }
                cur = next;
            }
        }
    }

    fn targets(&self, from: Square) -> Vec<Square> {
        let mut out = Vec::new();
        let Some(Piece { color, kind }) = self.at(from) else { return out };
        match kind {
            Kind::Pawn => {
                let (dir, home) = if color == Color::White { (-1, 6) } else { (1, 1) };
                if let Some(one) = offset(from, (dir, 0)).filter(|&s| self.at(s).is_none()) {
                    out.push(one);
                    if from.0 == home {
                        out.extend(offset(one, (dir, 0)).filter(|&s| self.at(s).is_none()));
                    }
                }
                for side in [-1, 1] {
                    if let Some(s) = offset(from, (dir, side)) {
                        if self.at(s).is_some_and(|p| p.color != color) {
                            out.push(s);
                        }
                    }
                }
            }
            Kind::Knight => self.slide(from, &JUMPS, 1, &mut out),
            Kind::Bishop => self.slide(from, &DIAGONAL, 7, &mut out),
            Kind::Rook => self.slide(from, &STRAIGHT, 7, &mut out),
            Kind::Queen | Kind::King => {
                let reach = if kind == Kind::King { 1 } else { 7 };
                let all = [DIAGONAL, STRAIGHT].concat();
                self.slide(from, &all, reach, &mut out);
            }
        }
        out
    }

    fn pieces(&self, color: Color) -> impl Iterator<Item = Square> + '_ {
        (0..64).map(|i| (i / 8, i % 8)).filter(move |&s| self.at(s).is_some_and(|p| p.color == color))
    }

    fn in_check(&self, color: Color) -> bool {
        let king = self.pieces(color).find(|&s| self.at(s).unwrap().kind == Kind::King);
        king.is_some_and(|k| self.pieces(!color).any(|s| self.targets(s).contains(&k)))
    }

    fn play(&self, from: Square, to: Square) -> Board {
        let mut next = self.clone();
        next.squares[to.0][to.1] = next.squares[from.0][from.1].take();
        next.turn = !self.turn;
        next
    }

    fn legal_moves(&self) -> Vec<(Square, Square)> {
        self.pieces(self.turn)
            .flat_map(|from| self.targets(from).into_iter().map(move |to| (from, to)))
            .filter(|&(from, to)| !self.play(from, to).in_check(self.turn))
            .collect()
    }
}

impl fmt::Display for Board {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, row) in self.squares.iter().enumerate() {
            write!(f, "{} ", 8 - i)?;
            for sq in row {
                write!(f, " {}", sq.map_or('.', Piece::symbol))?;
            }
            writeln!(f)?;
        }
        write!(f, "   a b c d e f g h")
    }
}

fn main() {
    let start = Board::from_fen("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w").unwrap();
    println!("{start}");
    println!("{} legal moves", start.legal_moves().len());
    let mid = Board::from_fen("4k3/8/8/3q4/8/2N5/4P3/4K2R w").unwrap();
    let mut moves: Vec<String> = mid.legal_moves().iter().map(|&(a, b)| name(a) + &name(b)).collect();
    moves.sort();
    println!("{}: {}", moves.len(), moves.join(" "));
    let after = mid.play((5, 2), (3, 3));
    println!("{after}\nblack in check: {}", after.in_check(Color::Black));
    let mate = Board::from_fen("R5k1/5ppp/8/8/8/8/8/K7 b").unwrap();
    println!("check {} moves {}", mate.in_check(mate.turn), mate.legal_moves().len());
    for bad in ["8/8 w", "9/8/8/8/8/8/8/8 w", "8/8/8/8/8/8/8/7x w", "8", "8/8/8/8/8/8/8/8 z"] {
        println!("{:?}", Board::from_fen(bad).map(|b| b.turn));
    }
}
