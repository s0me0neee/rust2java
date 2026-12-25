// Base64, hex dumps and checksums over raw bytes.
const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn encode(input: &[u8]) -> String {
    let mut out = String::with_capacity((input.len() + 2) / 3 * 4);
    for chunk in input.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = (b[0] as u32) << 16 | (b[1] as u32) << 8 | b[2] as u32;
        for i in 0..4 {
            if i <= chunk.len() {
                let idx = (n >> (18 - 6 * i)) & 0x3f;
                out.push(ALPHABET[idx as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

#[derive(Debug)]
enum DecodeError {
    BadLength(usize),
    BadByte { at: usize, byte: u8 },
}

fn value_of(byte: u8) -> Option<u8> {
    Some(match byte {
        b'A'..=b'Z' => byte - b'A',
        b'a'..=b'z' => byte - b'a' + 26,
        b'0'..=b'9' => byte - b'0' + 52,
        b'+' => 62,
        b'/' => 63,
        _ => return None,
    })
}

fn decode(text: &str) -> Result<Vec<u8>, DecodeError> {
    let bytes = text.as_bytes();
    if bytes.len() % 4 != 0 {
        return Err(DecodeError::BadLength(bytes.len()));
    }
    let mut out = Vec::new();
    for (block, quad) in bytes.chunks_exact(4).enumerate() {
        let pad = quad.iter().rev().take_while(|&&b| b == b'=').count();
        let mut n: u32 = 0;
        for (i, &byte) in quad.iter().enumerate() {
            let v = if i >= 4 - pad {
                0
            } else {
                value_of(byte).ok_or(DecodeError::BadByte { at: block * 4 + i, byte })?
            };
            n = n << 6 | u32::from(v);
        }
        let [_, a, b, c] = n.to_be_bytes();
        out.extend_from_slice(&[a, b, c][..3 - pad]);
    }
    Ok(out)
}

fn crc32(data: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for i in 0..256u32 {
        let mut c = i;
        for _ in 0..8 {
            c = if c & 1 == 1 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
        }
        table[i as usize] = c;
    }
    !data.iter().fold(!0u32, |crc, &b| table[((crc ^ b as u32) & 0xff) as usize] ^ (crc >> 8))
}

fn fnv1a(data: &[u8]) -> u64 {
    let mut hash = 0xcbf29ce484222325u64;
    for b in data {
        hash ^= *b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

fn adler32(data: &[u8]) -> u32 {
    let (a, b) = data.iter().fold((1u32, 0u32), |(a, b), &x| {
        let a = (a + x as u32) % 65521;
        (a, (b + a) % 65521)
    });
    (b << 16) | a
}

fn hexdump(data: &[u8]) {
    for (row, line) in data.chunks(16).enumerate() {
        let hex: Vec<String> = line.iter().map(|b| format!("{b:02x}")).collect();
        let text: String = line.iter().map(|&b| if b.is_ascii_graphic() || b == b' ' { b as char } else { '.' }).collect();
        println!("{:08x}  {:<47}  |{}|", row * 16, hex.join(" "), text);
    }
}

fn main() {
    for s in ["", "f", "fo", "foo", "foob", "fooba", "foobar"] {
        let e = encode(s.as_bytes());
        let d = decode(&e).unwrap();
        println!("{s:>7} -> {e:<8} -> {}", String::from_utf8(d).unwrap());
    }
    let blob: Vec<u8> = (0..=40u8).map(|i| i.wrapping_mul(7).wrapping_add(200)).collect();
    let e = encode(&blob);
    println!("{e}");
    assert_eq!(decode(&e).unwrap(), blob);
    hexdump(&blob);
    hexdump(b"Hello,\tworld!\n");

    let text = b"The quick brown fox jumps over the lazy dog";
    println!("crc32   {:08x}", crc32(text));
    println!("adler32 {:#010X}", adler32(text));
    println!("fnv1a   {:016x} = {}", fnv1a(text), fnv1a(text));

    for bad in ["abc", "ab*d", "Zm9v\u{e9}aa"] {
        match decode(bad) {
            Ok(v) => println!("ok {v:?}"),
            Err(DecodeError::BadLength(n)) => println!("bad length {n}"),
            Err(DecodeError::BadByte { at, byte }) => println!("bad byte {byte:#x} at {at}"),
        }
    }
}
