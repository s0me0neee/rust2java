fn number(user_number: &str) -> Option<String> {
    let mut digits: Vec<char> = Vec::new();
    for c in user_number.chars() {
        match c {
            '0'..='9' => digits.push(c),
            ' ' | '(' | ')' | '-' | '.' | '+' => {}
            _ => return None,
        }
    }
    if digits.len() == 11 && digits[0] == '1' {
        digits.remove(0);
    }
    if digits.len() != 10 {
        return None;
    }
    let ok = |i: usize| ('2'..='9').contains(&digits[i]);
    if !ok(0) || !ok(3) {
        return None;
    }
    Some(digits.into_iter().collect())
}

fn pretty(n: &str) -> String {
    format!("({}) {}-{}", &n[..3], &n[3..6], &n[6..])
}

fn main() {
    let inputs = [
        "(223) 456-7890",
        "223.456.7890",
        "+1 (223) 456-7890",
        "1 223 456 7890",
        "22234567890",
        "321234567890",
        "(023) 456-7890",
        "(223) 156-7890",
        "223-abc-7890",
        "223-@:!-7890",
        "123456789",
    ];
    let valid: Vec<String> = inputs.iter().filter_map(|s| number(s)).collect();
    for s in inputs {
        println!("{:<20} {:?}", s, number(s).as_deref().map(pretty));
    }
    println!("{} valid, unique {}", valid.len(), {
        let mut v = valid.clone();
        v.dedup();
        v.len()
    });
}
