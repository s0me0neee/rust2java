use std::collections::HashMap;

trait Plugin {
    fn name(&self) -> &str;
    fn apply(&self, input: &str) -> String;
    fn priority(&self) -> i32 {
        0
    }
}

struct Upper;
struct Repeat(usize);
struct Replace {
    from: String,
    to: String,
}

impl Plugin for Upper {
    fn name(&self) -> &str {
        "upper"
    }
    fn apply(&self, input: &str) -> String {
        input.to_uppercase()
    }
}

impl Plugin for Repeat {
    fn name(&self) -> &str {
        "repeat"
    }
    fn apply(&self, input: &str) -> String {
        input.repeat(self.0)
    }
    fn priority(&self) -> i32 {
        10
    }
}

impl Plugin for Replace {
    fn name(&self) -> &str {
        "replace"
    }
    fn apply(&self, input: &str) -> String {
        input.replace(&self.from, &self.to)
    }
    fn priority(&self) -> i32 {
        5
    }
}

struct Registry {
    plugins: Vec<Box<dyn Plugin>>,
    filters: HashMap<String, Box<dyn Fn(&str) -> bool>>,
}

impl Registry {
    fn new() -> Self {
        Registry { plugins: Vec::new(), filters: HashMap::new() }
    }
    fn add(&mut self, p: Box<dyn Plugin>) -> &mut Self {
        self.plugins.push(p);
        self.plugins.sort_by_key(|p| -p.priority());
        self
    }
    fn filter(&mut self, name: &str, f: impl Fn(&str) -> bool + 'static) {
        self.filters.insert(name.to_string(), Box::new(f));
    }
    fn run(&self, input: &str) -> String {
        let mut names: Vec<&String> = self.filters.keys().collect();
        names.sort();
        for n in names {
            if !(self.filters[n])(input) {
                return format!("rejected by {n}");
            }
        }
        self.plugins.iter().fold(input.to_string(), |acc, p| p.apply(&acc))
    }
}

fn main() {
    let mut reg = Registry::new();
    reg.add(Box::new(Upper))
        .add(Box::new(Repeat(2)))
        .add(Box::new(Replace { from: "a".into(), to: "o".into() }));
    let order: Vec<&str> = reg.plugins.iter().map(|p| p.name()).collect();
    println!("order {:?}", order);
    let max_len = 6;
    reg.filter("short", move |s| s.len() <= max_len);
    reg.filter("ascii", |s| s.is_ascii());
    for input in ["banana", "abc", "toolongword", "café"] {
        println!("{input} -> {}", reg.run(input));
    }
    let best = reg.plugins.iter().max_by_key(|p| p.priority()).map(|p| p.name());
    println!("best {:?}", best);
}
