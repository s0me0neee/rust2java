//! LZ77-style compression with a byte-oriented container format.
use std::fmt::Write;

const WINDOW: usize = 255;
const MIN_MATCH: usize = 3;
const MAGIC: [u8; 2] = *b"LZ";

#[derive(Debug, Clone, Copy)]
enum Token {
    Literal(u8),
    Match { distance: u8, length: u8 },
}

struct Encoder<'d> {
    data: &'d [u8],
    pos: usize,
}

impl<'d> Encoder<'d> {
    fn new(data: &'d [u8]) -> Self {
        Self { data, pos: 0 }
    }

    fn longest_match(&self) -> Option<(usize, usize)> {
        let start = self.pos.saturating_sub(WINDOW);
        let mut best = None;
        for candidate in start..self.pos {
            let length = self.data[candidate..].iter().zip(&self.data[self.pos..]).take(255).take_while(|(a, b)| a == b).count();
            if length >= MIN_MATCH && best.map_or(true, |(_, l)| length > l) {
                best = Some((self.pos - candidate, length));
            }
        }
        best
    }
}

impl Iterator for Encoder<'_> {
    type Item = Token;

    fn next(&mut self) -> Option<Token> {
        let byte = *self.data.get(self.pos)?;
        if let Some((distance, length)) = self.longest_match() {
            self.pos += length;
            return Some(Token::Match { distance: distance as u8, length: length as u8 });
        }
        self.pos += 1;
        Some(Token::Literal(byte))
    }
}

fn compress(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::from(MAGIC);
    out.extend((data.len() as u32).to_le_bytes());
    let tokens: Vec<Token> = Encoder::new(data).collect();
    for group in tokens.chunks(8) {
        let flags = group.iter().enumerate().fold(0u8, |acc, (i, t)| if let Token::Match { .. } = t { acc | 1 << i } else { acc });
        out.push(flags);
        for token in group {
            match *token {
                Token::Literal(b) => out.push(b),
                Token::Match { distance, length } => out.extend_from_slice(&[distance, length]),
            }
        }
    }
    out
}

struct Reader<'a> {
    bytes: &'a [u8],
}

impl<'a> Reader<'a> {
    fn byte(&mut self) -> Result<u8, String> {
        let (first, rest) = self.bytes.split_first().ok_or("unexpected end of input")?;
        self.bytes = rest;
        Ok(*first)
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        if self.bytes.len() < n {
            return Err(format!("wanted {n} bytes, have {}", self.bytes.len()));
        }
        let (head, tail) = self.bytes.split_at(n);
        self.bytes = tail;
        Ok(head)
    }
}

fn decompress(packed: &[u8]) -> Result<Vec<u8>, String> {
    let mut reader = Reader { bytes: packed };
    if reader.take(2)? != MAGIC {
        return Err("bad magic".into());
    }
    let size = u32::from_le_bytes(reader.take(4)?.try_into().map_err(|_| "size".to_string())?) as usize;
    let mut out: Vec<u8> = Vec::with_capacity(size);
    while out.len() < size {
        let flags = reader.byte()?;
        for bit in 0..8 {
            if out.len() >= size {
                break;
            }
            if flags >> bit & 1 == 0 {
                out.push(reader.byte()?);
            } else {
                let distance = reader.byte()? as usize;
                let length = reader.byte()? as usize;
                if distance == 0 || distance > out.len() {
                    return Err(format!("bad distance {distance} at {}", out.len()));
                }
                for _ in 0..length {
                    out.push(out[out.len() - distance]);
                }
            }
        }
    }
    Ok(out)
}

fn hex(bytes: &[u8]) -> String {
    let mut s = String::new();
    for b in bytes {
        write!(s, "{:02X}", b).unwrap();
    }
    s
}

fn main() {
    let samples = [
        "abracadabra abracadabra abracadabra".to_string(),
        "a".repeat(300),
        "no repeats".to_string(),
        String::new(),
        (0..40).map(|i| format!("{},", i % 7)).collect::<String>(),
    ];
    for s in &samples {
        let packed = compress(s.as_bytes());
        let back = decompress(&packed).expect("round trip");
        let ratio = if s.is_empty() { 0.0 } else { packed.len() as f64 / s.len() as f64 * 100.0 };
        println!("{:>3} -> {:>3} bytes ({ratio:5.1}%) ok={}", s.len(), packed.len(), back == s.as_bytes());
    }
    println!("{}", hex(&compress(b"hahahaha")));
    for t in Encoder::new(b"xyzxyzxyw") {
        println!("{t:?}");
    }
    let mut broken = compress(samples[0].as_bytes());
    broken.truncate(12);
    println!("{:?}", decompress(&broken));
    println!("{:?}", decompress(b"XX\0\0\0\0"));
    println!("{:?}", decompress(&[b'L', b'Z', 4, 0, 0, 0, 1, 9, 4]));
}
