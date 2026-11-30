use std::borrow::Cow;

fn normalize_spaces(s: &str) -> Cow<'_, str> {
    if !s.contains("  ") && !s.contains('\t') {
        return Cow::Borrowed(s);
    }
    let mut out = String::with_capacity(s.len());
    let mut last_space = false;
    for c in s.chars() {
        let space = c == ' ' || c == '\t';
        if space && last_space {
            continue;
        }
        out.push(if space { ' ' } else { c });
        last_space = space;
    }
    Cow::Owned(out)
}

fn censor<'a>(s: &'a str, banned: &[&str]) -> Cow<'a, str> {
    let mut text = Cow::Borrowed(s);
    for word in banned {
        if text.contains(word) {
            text = Cow::Owned(text.replace(word, &"*".repeat(word.len())));
        }
    }
    text
}

fn main() {
    let inputs = ["plain text", "too  many   spaces", "tab\tseparated", "darn it, darn"];
    for s in inputs {
        let n = normalize_spaces(s);
        let c = censor(&n, &["darn", "heck"]);
        println!("{:<22} -> {:<20} [{} chars]", format!("{:?}", s), c, c.chars().count());
    }
    let owned: Cow<str> = Cow::Owned(format!("{}d", "abc"));
    println!("{} {} {}", owned, owned.len(), owned.starts_with("ab"));
    let joined: String = inputs.iter().map(|s| normalize_spaces(s)).collect::<Vec<_>>().join("|");
    println!("{}", joined);
    let upper = censor("heck no", &["heck"]).into_owned().to_uppercase();
    println!("{}", upper);
}
