use std::collections::HashMap;

#[derive(Debug, Clone)]
struct User {
    name: String,
    email: Option<String>,
    manager: Option<u32>,
}

fn domain(u: &User) -> Option<&str> {
    u.email.as_deref().and_then(|e| e.split_once('@')).map(|(_, d)| d)
}

fn manager_name(db: &HashMap<u32, User>, id: u32) -> Option<String> {
    let mid = db.get(&id)?.manager?;
    Some(db.get(&mid)?.name.to_uppercase())
}

fn parse_pair(s: &str) -> Option<(i32, i32)> {
    let (a, b) = s.split_once(',')?;
    Some((a.trim().parse().ok()?, b.trim().parse().ok()?))
}

fn main() {
    let mut db = HashMap::new();
    db.insert(1, User { name: "root".into(), email: Some("root@corp.io".into()), manager: None });
    db.insert(2, User { name: "eve".into(), email: None, manager: Some(1) });
    db.insert(3, User { name: "sam".into(), email: Some("sam-at-home".into()), manager: Some(2) });
    db.insert(4, User { name: "kim".into(), email: Some("kim@lab.org".into()), manager: Some(9) });

    for id in 1..=5 {
        let u = db.get(&id);
        println!(
            "{id}: {} {:?} {:?}",
            u.map_or("?", |u| u.name.as_str()),
            u.and_then(domain),
            manager_name(&db, id)
        );
    }

    println!("{:?} {:?} {:?}", parse_pair("3, 4"), parse_pair("3;4"), parse_pair("x,1"));

    let a: Option<i32> = Some(4);
    let b: Option<i32> = None;
    println!("{:?} {:?}", a.filter(|x| x % 2 == 0), a.filter(|x| *x > 10));
    println!("{:?} {:?} {:?}", a.or(Some(9)), b.or(Some(9)), b.or_else(|| a.map(|x| x * 2)));
    println!("{:?} {:?}", a.xor(b), a.xor(Some(1)));
    println!("{:?} {:?}", a.zip(Some('z')), a.zip(b));
    println!("{:?} {:?}", a.and(Some("yes")), b.and(Some("yes")));
    println!("{} {}", a.map_or(0, |x| x * 3), b.map_or_else(|| -1, |x| x * 3));
    println!("{} {}", a.is_some_and(|x| x > 3), b.is_none());
    println!("{:?} {:?}", a.ok_or("missing"), b.ok_or_else(|| format!("missing #{}", 2)));
    println!("{} {}", b.unwrap_or_default(), a.unwrap_or(0));
    let nested: Option<Option<i32>> = Some(Some(7));
    println!("{:?}", nested.flatten());
    let r: Option<Result<i32, String>> = Some(Ok(3));
    println!("{:?}", r.transpose());

    let mut slot: Option<String> = None;
    slot.get_or_insert_with(|| "init".to_string()).push_str("-ed");
    println!("{:?}", slot);
    let old = slot.replace("new".into());
    println!("{:?} {:?}", old, slot);
    let taken = slot.take();
    println!("{:?} {:?}", taken, slot);
    let mut counter = Some(0);
    if let Some(c) = counter.as_mut() {
        *c += 5;
    }
    println!("{:?}", counter);
    let words = vec!["apple", "bob", "kayak", "tree"];
    let first_pal = words.iter().find(|w| w.chars().eq(w.chars().rev()));
    println!("{:?}", first_pal);
    let lens: Option<Vec<usize>> = words.iter().map(|w| if w.len() > 2 { Some(w.len()) } else { None }).collect();
    println!("{:?}", lens);
    let total: Option<i32> = ["1", "2", "x"].iter().map(|s| s.parse::<i32>().ok()).sum();
    println!("{:?}", total);
    let max_email = db.values().filter_map(|u| u.email.as_ref()).map(|e| e.len()).max();
    println!("{:?}", max_email);
    match (a, b) {
        (Some(x), None) if x > 2 => println!("only a: {x}"),
        (Some(_), Some(_)) => println!("both"),
        _ => println!("other"),
    }
    let label = if let Some(x @ 1..=5) = a { format!("small {x}") } else { "big".to_string() };
    println!("{label}");
    let Some(u) = db.get(&3) else { return };
    println!("{}", u.email.clone().unwrap_or_else(|| "none".into()));
    println!("{}", u.manager.map(|m| m.to_string()).unwrap_or_default());
}
