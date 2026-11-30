use std::collections::HashMap;
use std::io::{self, BufRead, Write};

#[derive(Debug)]
struct Item {
    name: String,
    qty: u32,
    price_cents: u64,
}

fn money(cents: u64) -> String {
    format!("${}.{:02}", cents / 100, cents % 100)
}

fn report(by_cat: &HashMap<String, Vec<Item>>) {
    let mut cats: Vec<&String> = by_cat.keys().collect();
    cats.sort();
    let width = by_cat
        .values()
        .flatten()
        .map(|i| i.name.len())
        .max()
        .unwrap_or(4)
        .max(4);
    for cat in cats {
        println!("[{}]", cat);
        for item in &by_cat[cat] {
            println!("  {:<width$} {:>4} {:>10}", item.name, item.qty, money(item.price_cents * item.qty as u64), width = width);
        }
    }
}

fn main() {
    let stdin = io::stdin();
    let mut by_cat: HashMap<String, Vec<Item>> = HashMap::new();
    let mut line = String::new();
    let mut handle = stdin.lock();
    loop {
        line.clear();
        if handle.read_line(&mut line).unwrap() == 0 {
            break;
        }
        let parts: Vec<&str> = line.trim().split_whitespace().collect();
        match parts.as_slice() {
            ["add", cat, name, qty, price] => {
                let (Ok(qty), Ok(price)) = (qty.parse::<u32>(), price.parse::<u64>()) else {
                    println!("bad numbers in {:?}", line.trim());
                    continue;
                };
                by_cat
                    .entry(cat.to_string())
                    .or_insert_with(Vec::new)
                    .push(Item { name: name.to_string(), qty, price_cents: price });
            }
            ["sell", name, n] => {
                let n: u32 = n.parse().unwrap_or(0);
                let found = by_cat.values_mut().flatten().find(|i| i.name == *name);
                match found {
                    Some(item) if item.qty >= n => {
                        item.qty -= n;
                        println!("sold {} {}", n, name);
                    }
                    Some(item) => println!("only {} {} left", item.qty, item.name),
                    None => println!("no such item: {}", name),
                }
            }
            ["report"] => report(&by_cat),
            ["quit", code] => {
                let total: u64 = by_cat.values().flatten().map(|i| i.price_cents * i.qty as u64).sum();
                println!("stock value {}", money(total));
                io::stdout().flush().unwrap();
                std::process::exit(code.parse().unwrap_or(1));
            }
            [] => {}
            other => println!("unknown command {:?}", other),
        }
    }
    println!("eof without quit");
}
