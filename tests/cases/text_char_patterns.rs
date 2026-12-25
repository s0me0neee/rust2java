fn main() {
    let mut s = String::from("k=v;x=y");
    s.push_str(" end");
    s = s.trim().to_string();
    println!(
        "{:?} {:?}",
        s.split_once(|c: char| c == ';'),
        s.rsplit_once(['=', ' '])
    );
    println!(
        "{:?} {:?}",
        s.find(|c| c == '='),
        s.rfind(char::is_whitespace)
    );
    println!(
        "{} {}",
        s.replace(['=', ';'], "$"),
        s.replace(char::is_alphabetic, ".")
    );
    println!("{} {}", s.contains(['z', 'q']), s.contains(&['y'][..]));
    println!(
        "{:?} {:?}",
        s.strip_prefix(|c: char| c == 'k'),
        s.strip_suffix(['a', 'b'])
    );
    let seps = vec!['=', ';'];
    println!("{:?}", s.split(&seps[..]).collect::<Vec<_>>());
    let q = '"';
    println!(
        "{} {}",
        "\"\"hi\"".trim_matches(q),
        "..a..".trim_end_matches(".")
    );
    let pre = "ab";
    println!(
        "{} {:?}",
        "ababc".trim_start_matches(pre),
        "x/\n".trim_end_matches('/')
    );
    println!("{:?}", "a-b_c".split(['-', '_']).rev().collect::<Vec<_>>());
    println!(
        "{:?}",
        "one  two"
            .split(' ')
            .map(|w| w.trim_matches(['o', 'e']))
            .collect::<Vec<_>>()
    );
    println!("{:?}", "1,2;3".rsplitn(2, [',', ';']).collect::<Vec<_>>());
    println!("{:?}", "a.b.".rsplit(['.']).collect::<Vec<_>>());
    println!("{}", "xx1yy".trim_matches(|c: char| c.is_alphabetic()));
    println!(
        "{:?}",
        "l1\nl2"
            .split(|c| matches!(c, '\n' | '1'))
            .collect::<Vec<_>>()
    );
    more();
    let words = ["a,b", "c;d"];
    for w in words {
        println!("{:?}", w.split_once([',', ';']).map(|(a, b)| (b, a)));
    }
}
#[allow(dead_code)]
fn by<F: Fn(char) -> bool>(s: &str, f: F) -> (usize, Option<usize>, Vec<&str>) {
    (s.matches(&f).count(), s.find(&f), s.split(f).collect())
}
#[allow(dead_code)]
fn more() {
    println!("{:?}", by("a1b2", |c| c.is_ascii_digit()));
    let p = |c: char| c == 'b';
    println!(
        "{} {:?} {}",
        "abc".contains(p),
        "abc".split_once(p),
        "abc".trim_start_matches(p)
    );
    println!(
        "{:?}",
        "a,b;c".match_indices([',', ';']).collect::<Vec<_>>()
    );
    println!("{:?}", "a,b;c".matches([',', ';']).collect::<Vec<_>>());
}
