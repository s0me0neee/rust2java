use std::error::Error;

macro_rules! read_token {
    () => {{
        use std::io::{self, Read};
        let token: Vec<u8> = io::stdin()
            .lock()
            .bytes()
            .map(|b| b.unwrap())
            .skip_while(|b| b.is_ascii_whitespace())
            .take_while(|b| !b.is_ascii_whitespace())
            .collect();
        String::from_utf8(token).unwrap()
    }};
    ($t:ty) => {{
        let s = read_token!();
        s.parse::<$t>().unwrap()
    }};
}

fn main() -> Result<(), Box<dyn Error>> {
    let n = read_token!(usize);
    let mut sum = 0i64;
    for _ in 0..n {
        sum += read_token!(i64);
    }
    println!("{sum}");
    Ok(())
}
