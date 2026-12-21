fn title_case(s: &str) -> String {
    s.split_whitespace()
        .map(|w| {
            let mut cs = w.chars();
            match cs.next() {
                Some(f) => f.to_uppercase().collect::<String>() + &cs.as_str().to_lowercase(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn caesar(s: &str, shift: u8) -> String {
    s.chars()
        .map(|c| {
            if c.is_ascii_lowercase() {
                (((c as u8 - b'a' + shift) % 26) + b'a') as char
            } else if c.is_ascii_uppercase() {
                (((c as u8 - b'A' + shift) % 26) + b'A') as char
            } else {
                c
            }
        })
        .collect()
}

fn compress_spaces(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut prev_space = false;
    for c in s.trim().chars() {
        if c == ' ' {
            if !prev_space {
                out.push(c);
            }
            prev_space = true;
        } else {
            out.push(c);
            prev_space = false;
        }
    }
    out
}

fn main() {
    println!("{}", title_case("the qUICK  brown fox"));
    println!("{}", caesar("Hello, World!", 3));
    println!("[{}]", compress_spaces("   a  lot   of    space  "));

    let path = "/usr/local/lib/rustlib/x86_64/lib.rlib";
    println!("{:?}", path.rsplit_once('/'));
    println!("{:?}", path.split_once("/lib"));
    println!("{:?}", path.rfind("lib"));
    println!("{:?}", path.find('x').map(|i| &path[i..i + 6]));
    let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
    println!("{} parts, last {:?}", parts.len(), parts.last());
    let ext = path.rsplit('.').next().unwrap_or("");
    println!("ext {ext}");

    let csv = "name;age;;city;";
    let fields: Vec<&str> = csv.split(';').collect();
    println!("{:?}", fields);
    let term: Vec<&str> = csv.split_terminator(';').collect();
    println!("{:?}", term);
    let first2: Vec<&str> = csv.splitn(3, ';').collect();
    println!("{:?}", first2);

    let s = "  ##Heading##  ";
    println!("[{}]", s.trim().trim_matches('#'));
    println!("[{}]", s.trim_start());
    println!("[{}]", s.trim_end().trim_end_matches('#'));
    println!("{:?}", "v1.2.3".strip_prefix('v'));
    println!("{:?}", "data.json".strip_suffix(".csv"));

    let word = "Mississippi";
    println!("{}", word.replace("ss", "SS"));
    println!("{}", word.replacen('i', "I", 2));
    println!("{}", word.matches("ssi").count());
    let idx: Vec<usize> = word.match_indices('s').map(|(i, _)| i).collect();
    println!("{:?}", idx);
    println!("{}", word.to_ascii_uppercase());
    println!("{}", word.chars().rev().collect::<String>());
    println!("{}", "ab".repeat(3));
    println!("{}", word.eq_ignore_ascii_case("MISSISSIPPI"));
    println!("{:?}", word.char_indices().filter(|(_, c)| *c == 'p').collect::<Vec<_>>());

    let mut buf = String::from("hello");
    buf.insert(0, '>');
    buf.insert_str(1, "> ");
    buf.push_str(" world");
    println!("{buf} ({})", buf.len());
    buf.truncate(8);
    println!("{buf}");
    let popped = buf.pop();
    println!("{buf} {:?}", popped);
    buf.retain(|c| c != 'l');
    println!("{buf}");
    let removed = buf.remove(0);
    println!("{buf} {removed}");
    buf.clear();
    println!("empty: {}", buf.is_empty());

    let lines = "alpha\nbeta\r\ngamma\n";
    for (n, l) in lines.lines().enumerate() {
        println!("{n}:{l}:{}", l.len());
    }
    let digits: u32 = "a1b2c3".chars().filter_map(|c| c.to_digit(10)).sum();
    println!("{digits}");
    let bytes = "AZ az".as_bytes();
    println!("{:?}", bytes);
    println!("{}", String::from_utf8(bytes.to_vec()).unwrap());
    println!("{}", "straße".chars().count());
    println!("{}", "abc" < "abd");
    println!("{:?}", "b".cmp("a"));
}
