fn main() {
    let s = "a1b22c;d,e  f";
    println!(
        "{:?}",
        s.split(|c: char| c.is_ascii_digit()).collect::<Vec<_>>()
    );
    println!("{:?}", s.split(&[';', ','][..]).collect::<Vec<_>>());
    println!(
        "{:?}",
        s.split([';', ',', ' '])
            .filter(|x| !x.is_empty())
            .collect::<Vec<_>>()
    );
    println!(
        "{:?}",
        s.splitn(2, |c: char| c == ';' || c == ',')
            .collect::<Vec<_>>()
    );
    println!(
        "{:?}",
        s.rsplitn(2, |c: char| !c.is_alphanumeric())
            .collect::<Vec<_>>()
    );
    println!("{:?}", s.split_once(|c: char| c.is_ascii_punctuation()));
    println!("{:?}", s.rsplit(|c: char| c == ' ').collect::<Vec<_>>());
    println!(
        "{:?}",
        s.split_inclusive(|c: char| c.is_ascii_digit())
            .collect::<Vec<_>>()
    );
    println!(
        "{:?}",
        "x;y;".split_terminator(|c| c == ';').collect::<Vec<_>>()
    );
    println!(
        "{:?} {:?}",
        s.trim_matches(|c: char| c == 'a' || c == 'f'),
        s.trim_start_matches(['a', '1'])
    );
    println!(
        "{:?} {:?} {:?}",
        s.find(|c: char| c.is_ascii_digit()),
        s.rfind([';', ',']),
        s.contains(|c: char| c == '9')
    );
    println!(
        "{} {:?}",
        s.replace(|c: char| c.is_ascii_digit(), "#"),
        s.matches(|c: char| c.is_ascii_digit()).collect::<Vec<_>>()
    );
    println!(
        "{:?}",
        s.char_indices()
            .filter(|(_, c)| c.is_ascii_digit())
            .map(|(i, _)| i)
            .collect::<Vec<_>>()
    );
    let pred = |c: char| c.is_whitespace();
    println!("{:?}", s.split(pred).count());
    println!("{:?}", s.split(char::is_whitespace).collect::<Vec<_>>());
    println!(
        "{:?}",
        s.match_indices(|c: char| c == 'b').collect::<Vec<_>>()
    );
    println!(
        "{} {}",
        s.starts_with(|c: char| c == 'a'),
        s.ends_with(['x', 'f'])
    );
    println!(
        "{:?}",
        s.strip_prefix('a')
            .and_then(|r| r.strip_suffix(char::is_alphabetic))
    );
}
