use std::fmt::Write;

const ONES: [&str; 20] = [
    "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve",
    "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen",
];
const TENS: [&str; 10] = ["", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];
const SCALES: &[(u64, &str)] = &[(1_000_000_000, "billion"), (1_000_000, "million"), (1_000, "thousand"), (100, "hundred")];

static ROMAN: [(u32, &str); 13] = [
    (1000, "M"), (900, "CM"), (500, "D"), (400, "CD"), (100, "C"), (90, "XC"),
    (50, "L"), (40, "XL"), (10, "X"), (9, "IX"), (5, "V"), (4, "IV"), (1, "I"),
];

fn words(n: u64) -> String {
    match n {
        0..=19 => ONES[n as usize].to_string(),
        20..=99 => {
            let tens = TENS[(n / 10) as usize];
            match n % 10 {
                0 => tens.to_string(),
                r => format!("{tens}-{}", ONES[r as usize]),
            }
        }
        _ => {
            let &(scale, name) = SCALES.iter().find(|(s, _)| *s <= n).expect("n is at least 100");
            let mut out = format!("{} {}", words(n / scale), name);
            let rest = n % scale;
            if rest > 0 {
                let joiner = if rest < 100 { " and " } else { " " };
                write!(out, "{joiner}{}", words(rest)).unwrap();
            }
            out
        }
    }
}

fn to_roman(mut n: u32) -> Option<String> {
    if !(1..4000).contains(&n) {
        return None;
    }
    let mut out = String::new();
    for &(value, sym) in ROMAN.iter() {
        while n >= value {
            out.push_str(sym);
            n -= value;
        }
    }
    Some(out)
}

fn from_roman(s: &str) -> Result<u32, char> {
    let digit = |c: char| match c {
        'I' => Ok(1u32),
        'V' => Ok(5),
        'X' => Ok(10),
        'L' => Ok(50),
        'C' => Ok(100),
        'D' => Ok(500),
        'M' => Ok(1000),
        other => Err(other),
    };
    let mut total = 0;
    let mut prev = 0;
    for c in s.chars().rev() {
        let v = digit(c)?;
        if v < prev {
            total -= v;
        } else {
            total += v;
            prev = v;
        }
    }
    Ok(total)
}

fn ordinal(n: u32) -> String {
    let suffix = match (n % 10, n % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{n}{suffix}")
}

fn grouped(n: i64) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut parts: Vec<String> = digits
        .as_bytes()
        .rchunks(3)
        .map(|c| String::from_utf8(c.to_vec()).unwrap())
        .collect();
    parts.reverse();
    let sign = if n < 0 { "-" } else { "" };
    format!("{sign}{}", parts.join(","))
}

fn title_case(s: &str) -> String {
    s.split(' ')
        .map(|w| {
            let mut cs = w.chars();
            match cs.next() {
                Some(first) => first.to_uppercase().collect::<String>() + cs.as_str(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn main() {
    for n in [0, 7, 13, 40, 85, 100, 101, 342, 1000, 1015, 12_345, 1_000_001, 7_250_300_019] {
        println!("{:>14}  {}", grouped(n as i64), words(n));
    }
    println!("{} {}", grouped(-1234567), grouped(-999));
    println!("{}", title_case(&words(2468)));
    for n in [1, 4, 9, 14, 40, 90, 400, 1994, 2024, 3999] {
        let r = to_roman(n).unwrap();
        assert_eq!(from_roman(&r), Ok(n));
        print!("{r} ");
    }
    println!();
    println!("{:?} {:?} {:?}", to_roman(0), to_roman(4000), from_roman("MXQ"));
    let line: Vec<String> = [1, 2, 3, 4, 11, 12, 13, 21, 102, 113].iter().map(|&n| ordinal(n)).collect();
    println!("{}", line.join(" "));
}
