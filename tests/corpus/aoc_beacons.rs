use std::collections::HashSet;
use std::io::{self, Read};

#[derive(Debug)]
struct Sensor {
    pos: (i64, i64),
    beacon: (i64, i64),
}

impl Sensor {
    fn radius(&self) -> i64 {
        (self.pos.0 - self.beacon.0).abs() + (self.pos.1 - self.beacon.1).abs()
    }

    fn span_at(&self, row: i64) -> Option<(i64, i64)> {
        let left = self.radius() - (self.pos.1 - row).abs();
        (left >= 0).then(|| (self.pos.0 - left, self.pos.0 + left))
    }
}

fn nums(line: &str) -> Vec<i64> {
    line.split(|c: char| !(c.is_ascii_digit() || c == '-'))
        .filter(|t| !t.is_empty())
        .map(|t| t.parse().unwrap())
        .collect()
}

fn merged(sensors: &[Sensor], row: i64) -> Vec<(i64, i64)> {
    let mut spans: Vec<(i64, i64)> = sensors.iter().filter_map(|s| s.span_at(row)).collect();
    spans.sort_unstable();
    let mut out: Vec<(i64, i64)> = Vec::new();
    for (a, b) in spans {
        if let Some(last) = out.last_mut() {
            if a <= last.1 + 1 {
                last.1 = last.1.max(b);
                continue;
            }
        }
        out.push((a, b));
    }
    out
}

fn main() {
    let mut text = String::new();
    io::stdin().read_to_string(&mut text).unwrap();
    let mut lines = text.lines();
    let row: i64 = lines.next().unwrap().parse().unwrap();
    let limit: i64 = lines.next().unwrap().parse().unwrap();
    let sensors: Vec<Sensor> = lines
        .map(nums)
        .map(|n| Sensor { pos: (n[0], n[1]), beacon: (n[2], n[3]) })
        .collect();
    let beacons_on_row: HashSet<i64> =
        sensors.iter().filter(|s| s.beacon.1 == row).map(|s| s.beacon.0).collect();
    let covered: i64 = merged(&sensors, row).iter().map(|(a, b)| b - a + 1).sum();
    println!("part 1: {}", covered - beacons_on_row.len() as i64);
    let found = (0..=limit).find_map(|y| {
        let spans = merged(&sensors, y);
        let mut x = 0;
        for (a, b) in spans {
            if a > x {
                return Some((x, y));
            }
            x = x.max(b + 1);
        }
        (x <= limit).then_some((x, y))
    });
    match found {
        Some((x, y)) => println!("part 2: {} at {:?}", x * 4_000_000 + y, (x, y)),
        None => println!("part 2: none"),
    }
}
