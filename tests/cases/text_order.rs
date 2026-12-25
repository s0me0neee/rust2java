fn n(x: i32) -> i32 {
    print!("{x} ");
    x
}

fn u(x: usize) -> usize {
    print!("{x} ");
    x
}

fn s(x: &str) -> String {
    print!("{x} ");
    x.to_string()
}

fn main() {
    println!("{:?}", s("a,b").split(&s(",")).count());
    println!("{:?}", s("abc").replace(&s("b"), &s("x")));
    println!("{:?}", s("abcb").replacen(&s("b"), &s("x"), u(1)));
    println!("{:?}", s("abc").find(&s("c")));
    println!("{:?}", s("abc").contains(&s("c")));
    println!("{:?}", s("abc").starts_with(&s("a")));
    println!("{:?}", s("k=v").split_once(&s("=")).map(|(a, b)| (b.to_string(), a.to_string())));
    println!("{:?}", s("abc").strip_prefix(&s("a")).map(str::to_string));
    println!("{:?}", s("ab").repeat(u(2)));
    println!("{:?}", s("abc").chars().nth(u(1)));
    println!("{:?}", s("abc") + &s("d"));
    println!("{:?}", s("abc").get(u(0)..u(2)).map(str::to_string));
    println!("{:?}", s("abc")[u(1)..].to_string());
    println!("{:?}", s("a-b-c").splitn(u(2), &s("-")).map(str::to_string).collect::<Vec<_>>());
    println!("{:?}", s("a-b-c").rsplit_once(&s("-")).map(|(a, _)| a.len()));
    println!("{:?}", s("abc").eq_ignore_ascii_case(&s("ABC")));
    println!("{:?}", s("5").parse::<i32>().unwrap_or(n(3)));
    println!("{:?}", s("x").parse::<i32>().unwrap_or(n(3)));
    println!("{:?}", s("abc").cmp(&s("abd")));
    println!("{:?}", s("abc").trim_end_matches(s("c").as_str()).len());
    println!("{:?}", s("abc").char_indices().map(|(i, c)| (c, i + u(1))).collect::<Vec<_>>());
    println!("{:?}", format!("{} {:?} {:>w$}", n(1), s("q"), n(3), w = u(4)));
    println!("{:?}", format!("{1} {0} {1}", n(1), n(2)));
    println!("{:?}", format!("{a} {b} {a}", b = n(1), a = n(2)));
    println!("{:?}", format!("{:.*}", u(2), n(3) as f64));
    println!("{:?}", s("abc").bytes().map(|b| b as i32 + n(1)).sum::<i32>());
}
