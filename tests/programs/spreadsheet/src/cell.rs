use crate::sheet::SheetError;
use std::fmt;
use std::ops::RangeInclusive;
use std::str::FromStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CellRef {
    pub col: u16,
    pub row: u16,
}

impl CellRef {
    pub const fn new(col: u16, row: u16) -> Self {
        Self { col, row }
    }

    pub fn column_name(col: u16) -> String {
        let mut n = col + 1;
        let mut name = Vec::new();
        while n > 0 {
            n -= 1;
            name.push(b'A' + (n % 26) as u8);
            n /= 26;
        }
        name.reverse();
        String::from_utf8(name).expect("ascii")
    }
}

impl fmt::Display for CellRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", CellRef::column_name(self.col), self.row + 1)
    }
}

impl FromStr for CellRef {
    type Err = SheetError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let bad = || SheetError::BadRef(s.to_string());
        let split = s.find(|c: char| c.is_ascii_digit()).ok_or_else(bad)?;
        let (letters, digits) = s.split_at(split);
        if letters.is_empty() || !letters.chars().all(|c| c.is_ascii_uppercase()) {
            return Err(bad());
        }
        let col = letters.bytes().fold(0u16, |n, b| n * 26 + (b - b'A' + 1) as u16) - 1;
        let row: u16 = digits.parse().map_err(|_| bad())?;
        Ok(CellRef { col, row: row.checked_sub(1).ok_or_else(bad)? })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Area {
    pub from: CellRef,
    pub to: CellRef,
}

impl Area {
    fn rows(&self) -> RangeInclusive<u16> {
        self.from.row.min(self.to.row)..=self.from.row.max(self.to.row)
    }

    pub fn cells(&self) -> impl Iterator<Item = CellRef> + '_ {
        let cols = self.from.col.min(self.to.col)..=self.from.col.max(self.to.col);
        cols.flat_map(move |col| self.rows().map(move |row| CellRef { col, row }))
    }
}
