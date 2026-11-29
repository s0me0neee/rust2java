struct Record<'a> {
    name: &'a str,
    dept: &'a str,
    salary: u32,
}

struct Highlighter<'t> {
    text: &'t str,
}

impl<'t> Highlighter<'t> {
    fn words_with(&self, needle: char) -> Vec<&'t str> {
        self.text.split_whitespace().filter(|w| w.contains(needle)).collect()
    }

    fn first_sentence(&self) -> &'t str {
        match self.text.find('.') {
            Some(i) => &self.text[..=i],
            None => self.text,
        }
    }
}

fn longest<'a>(a: &'a str, b: &'a str) -> &'a str {
    if a.len() >= b.len() { a } else { b }
}

fn parse<'a>(csv: &'a str) -> Vec<Record<'a>> {
    csv.lines()
        .skip(1)
        .filter_map(|line| {
            let mut f = line.split(',').map(str::trim);
            let name = f.next()?;
            let dept = f.next()?;
            let salary = f.next()?.parse().ok()?;
            Some(Record { name, dept, salary })
        })
        .collect()
}

fn top_by_dept<'r, 'a>(recs: &'r [Record<'a>], dept: &str) -> Option<&'r Record<'a>> {
    recs.iter().filter(|r| r.dept == dept).max_by_key(|r| r.salary)
}

fn main() {
    let csv = "name,dept,salary\nAda, eng, 120\nGrace, eng, 135\nLinus, ops, 90\nbroken line\nKen, ops, 95\nBarbara, research, 140";
    let recs = parse(csv);
    println!("{} records", recs.len());
    for d in ["eng", "ops", "sales"] {
        match top_by_dept(&recs, d) {
            Some(r) => println!("top {}: {} ({})", d, r.name, r.salary),
            None => println!("top {}: none", d),
        }
    }
    let total: u32 = recs.iter().map(|r| r.salary).sum();
    let names: Vec<&str> = recs.iter().map(|r| r.name).collect();
    println!("total {} avg {:.1} longest name {}", total, total as f64 / recs.len() as f64, names.iter().fold("", |a, b| longest(a, b)));

    let story = String::from("Rust borrows wisely. Java collects garbage. Both run fast.");
    let h = Highlighter { text: &story };
    println!("{:?}", h.words_with('a'));
    println!("{:?}", h.first_sentence());
    let first;
    {
        let other = String::from("tiny");
        first = longest(h.first_sentence(), "short").to_string();
        println!("{}", longest(&other, "mini"));
    }
    println!("{}", first);
}
