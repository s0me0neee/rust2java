#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    InvalidInputBase,
    InvalidOutputBase,
    InvalidDigit(u32),
}

pub fn convert(number: &[u32], from_base: u32, to_base: u32) -> Result<Vec<u32>, Error> {
    if from_base < 2 {
        return Err(Error::InvalidInputBase);
    }
    if to_base < 2 {
        return Err(Error::InvalidOutputBase);
    }
    if let Some(&bad) = number.iter().find(|&&d| d >= from_base) {
        return Err(Error::InvalidDigit(bad));
    }
    let mut value = number.iter().fold(0u64, |acc, &d| acc * from_base as u64 + d as u64);
    if value == 0 {
        return Ok(vec![0]);
    }
    let mut out = Vec::new();
    while value > 0 {
        out.push((value % to_base as u64) as u32);
        value /= to_base as u64;
    }
    out.reverse();
    Ok(out)
}

fn main() {
    let cases: &[(&[u32], u32, u32)] = &[
        (&[1, 0, 1, 0, 1, 0], 2, 10),
        (&[4, 2], 10, 2),
        (&[3, 46, 60], 97, 73),
        (&[], 2, 10),
        (&[0, 0, 0], 10, 2),
        (&[1, 2], 1, 10),
        (&[1, 2], 10, 0),
        (&[1, 7, 2], 7, 10),
    ];
    for (digits, from, to) in cases {
        let res = convert(digits, *from, *to);
        println!("{:?} {}->{}: {:?}", digits, from, to, res);
    }
    let roundtrip = convert(&convert(&[2, 0, 2, 6], 10, 16).unwrap(), 16, 10);
    println!("{}", roundtrip.map(|d| d.iter().map(|x| x.to_string()).collect::<String>()).unwrap_or_default());
}
