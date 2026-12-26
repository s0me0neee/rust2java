use std::fmt;
use std::ops::{Add, AddAssign, Sub};
use std::str::FromStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct Date {
    year: i32,
    month: u8,
    day: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Days(i64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
enum Weekday {
    Mon = 1,
    Tue,
    Wed,
    Thu,
    Fri,
    Sat,
    Sun,
}

impl Weekday {
    const ALL: [Weekday; 7] =
        [Weekday::Mon, Weekday::Tue, Weekday::Wed, Weekday::Thu, Weekday::Fri, Weekday::Sat, Weekday::Sun];

    fn is_weekend(self) -> bool {
        matches!(self, Weekday::Sat | Weekday::Sun)
    }
}

const fn is_leap(y: i32) -> bool {
    y % 4 == 0 && (y % 100 != 0 || y % 400 == 0)
}

fn days_in_month(y: i32, m: u8) -> u8 {
    match m {
        2 if is_leap(y) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

impl Date {
    fn new(year: i32, month: u8, day: u8) -> Option<Date> {
        if !(1..=12).contains(&month) || day == 0 || day > days_in_month(year, month) {
            return None;
        }
        Some(Date { year, month, day })
    }

    fn to_ordinal(self) -> i64 {
        let y = i64::from(self.year) - 1;
        let before: i64 = (1..self.month).map(|m| i64::from(days_in_month(self.year, m))).sum();
        y * 365 + y / 4 - y / 100 + y / 400 + before + self.day as i64
    }

    fn from_ordinal(mut n: i64) -> Date {
        let mut year = (n / 366) as i32 + 1;
        while (Date { year: year + 1, month: 1, day: 1 }).to_ordinal() <= n {
            year += 1;
        }
        n -= Date { year, month: 1, day: 1 }.to_ordinal();
        let mut month = 1u8;
        loop {
            let len = i64::from(days_in_month(year, month));
            if n < len {
                return Date { year, month, day: n as u8 + 1 };
            }
            n -= len;
            month += 1;
        }
    }

    fn weekday(self) -> Weekday {
        Weekday::ALL[((self.to_ordinal() - 1) % 7) as usize]
    }

    fn end_of_month(self) -> Self {
        Date { day: days_in_month(self.year, self.month), ..self }
    }
}

impl Add<Days> for Date {
    type Output = Date;
    fn add(self, d: Days) -> Date {
        Date::from_ordinal(self.to_ordinal() + d.0)
    }
}

impl AddAssign<Days> for Date {
    fn add_assign(&mut self, d: Days) {
        *self = *self + d;
    }
}

impl Sub for Date {
    type Output = Days;
    fn sub(self, other: Date) -> Days {
        Days(self.to_ordinal() - other.to_ordinal())
    }
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

impl FromStr for Date {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        let mut parts = s.splitn(3, '-');
        let mut next = |what: &str| parts.next().ok_or_else(|| format!("missing {what} in {s:?}"));
        let year = next("year")?.parse::<i32>().map_err(|e| e.to_string())?;
        let month = next("month")?.parse::<u8>().map_err(|e| e.to_string())?;
        let day = next("day")?.parse::<u8>().map_err(|e| e.to_string())?;
        Date::new(year, month, day).ok_or(format!("{s} is not a real date"))
    }
}

fn print_month(year: i32, month: u8) {
    let first = Date { year, month, day: 1 };
    let names: Vec<String> = Weekday::ALL.iter().map(|d| format!("{d:?}")[..2].to_string()).collect();
    println!("{:^20}", format!("{year}/{month:02}"));
    println!("{}", names.join(" "));
    let offset = first.weekday() as usize - 1;
    print!("{}", "   ".repeat(offset));
    for day in 1..=first.end_of_month().day {
        print!("{day:>2}");
        let end_of_week = (offset + day as usize) % 7 == 0;
        print!("{}", if end_of_week { '\n' } else { ' ' });
    }
    println!();
}

fn main() {
    let start: Date = "2024-02-27".parse().unwrap();
    let mut d = start;
    for _ in 0..4 {
        println!("{d} {:?}{}", d.weekday(), if d.weekday().is_weekend() { " *" } else { "" });
        d += Days(1);
    }
    println!("{} {}", start + Days(366), start + Days(-60));
    let xmas = Date::new(2024, 12, 25).unwrap();
    println!("{:?} {}", xmas - start, (xmas - start).0 / 7);
    println!("{} {:?}", start < xmas, start.max(xmas));
    print_month(2024, 2);
    let workdays = (0..31).map(|i| Date::new(2024, 3, 1).unwrap() + Days(i)).filter(|d| !d.weekday().is_weekend()).count();
    println!("workdays in March 2024: {workdays}");
    for s in ["2023-02-29", "2024-13-01", "2024-1", "x-1-1", "2024-02-300"] {
        println!("{:?}", s.parse::<Date>());
    }
}
