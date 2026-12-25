use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::{self, BufRead};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Level {
    Debug,
    Info,
    Warn,
    Error,
}

impl TryFrom<&str> for Level {
    type Error = String;
    fn try_from(s: &str) -> Result<Self, String> {
        Ok(match s {
            "DEBUG" => Level::Debug,
            "INFO" => Level::Info,
            "WARN" => Level::Warn,
            "ERROR" => Level::Error,
            _ => return Err(format!("unknown level {s}")),
        })
    }
}

#[derive(Debug)]
struct Entry {
    seconds: u32,
    level: Level,
    module: String,
    message: String,
    fields: Vec<(String, String)>,
}

fn parse_time(s: &str) -> Option<u32> {
    let mut parts = s.splitn(3, ':').map(|p| p.parse::<u32>().ok());
    let (h, m, s) = (parts.next()??, parts.next()??, parts.next()??);
    (h < 24 && m < 60 && s < 60).then(|| h * 3600 + m * 60 + s)
}

fn parse_line(line: &str) -> Result<Entry, String> {
    let mut words = line.split_whitespace();
    let time = words.next().ok_or("empty line")?;
    let seconds = parse_time(time).ok_or_else(|| format!("bad time {time}"))?;
    let level = Level::try_from(words.next().ok_or("no level")?)?;
    let module = words.next().and_then(|m| m.strip_suffix(':')).ok_or("no module")?.to_string();
    let (fields, message): (Vec<&str>, Vec<&str>) = words.partition(|w| w.contains('='));
    let fields = fields
        .iter()
        .map(|f| {
            let mut kv = f.split('=');
            (kv.next().unwrap().to_string(), kv.next().unwrap_or_default().to_string())
        })
        .collect();
    Ok(Entry { seconds, level, module, message: message.join(" "), fields })
}

impl Entry {
    fn field(&self, name: &str) -> Option<&String> {
        self.fields.iter().find(|(k, _)| k == name).map(|(_, v)| v)
    }
}

fn percentile(sorted: &[u32], p: f64) -> u32 {
    let rank = (p / 100.0 * (sorted.len() - 1) as f64).round() as usize;
    sorted[rank]
}

fn main() {
    let stdin = io::stdin();
    let mut entries = Vec::new();
    let mut rejected = 0;
    for (n, line) in stdin.lock().lines().map(|l| l.unwrap()).enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        match parse_line(&line) {
            Ok(e) => entries.push(e),
            Err(why) => {
                rejected += 1;
                println!("skip {}: {}", n + 1, why);
            }
        }
    }
    println!("{} entries, {rejected} rejected", entries.len());

    let mut by_level: BTreeMap<Level, Vec<&Entry>> = BTreeMap::new();
    for e in &entries {
        by_level.entry(e.level).or_default().push(e);
    }
    for (level, list) in by_level.iter().rev() {
        let modules: HashSet<&str> = list.iter().map(|e| e.module.as_str()).collect();
        let mut modules: Vec<_> = modules.into_iter().collect();
        modules.sort_unstable();
        println!("{:<6}{:>3}  {}", format!("{level:?}"), list.len(), modules.join(","));
    }

    let mut latencies: Vec<u32> = entries.iter().filter_map(|e| e.field("ms")?.parse().ok()).collect();
    latencies.sort();
    if let [first, .., last] = latencies.as_slice() {
        println!("latency min={first} max={last} p50={} p90={}", percentile(&latencies, 50.0), percentile(&latencies, 90.0));
    }

    let mut users: HashMap<&str, (usize, u32)> = HashMap::new();
    for e in &entries {
        if let Some(user) = e.field("user") {
            let slot = users.entry(user).or_insert((0, 0));
            slot.0 += 1;
            slot.1 = slot.1.max(e.seconds);
        }
    }
    let mut ranking: Vec<(&&str, &(usize, u32))> = users.iter().collect();
    ranking.sort_by_key(|(name, (count, _))| (std::cmp::Reverse(*count), **name));
    for (name, (count, last)) in ranking.iter().take(3) {
        println!("{name}: {count} last {:02}:{:02}:{:02}", last / 3600, last / 60 % 60, last % 60);
    }

    let bursts = entries.windows(3).filter(|w| w[2].seconds - w[0].seconds <= 2 && w.iter().all(|e| e.level >= Level::Warn)).count();
    println!("bursts {bursts}");
    if let Some(worst) = entries.iter().filter(|e| e.level == Level::Error).max_by_key(|e| e.message.len()) {
        println!("longest error: {} ({})", worst.message, worst.module);
    }
    let gap = entries.iter().zip(entries.iter().skip(1)).map(|(a, b)| b.seconds.abs_diff(a.seconds)).max();
    println!("largest gap {:?}", gap);
}
