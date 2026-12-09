use std::collections::HashMap;

#[derive(Default)]
struct Record {
    win: u32,
    draw: u32,
    loss: u32,
}

impl Record {
    fn played(&self) -> u32 {
        self.win + self.draw + self.loss
    }
    fn points(&self) -> u32 {
        self.win * 3 + self.draw
    }
}

pub fn tally(match_results: &str) -> String {
    let mut table: HashMap<&str, Record> = HashMap::new();
    for line in match_results.lines() {
        let parts: Vec<&str> = line.split(';').collect();
        let [home, away, outcome] = parts[..] else { continue };
        match outcome {
            "win" => {
                table.entry(home).or_default().win += 1;
                table.entry(away).or_default().loss += 1;
            }
            "loss" => {
                table.entry(home).or_default().loss += 1;
                table.entry(away).or_default().win += 1;
            }
            "draw" => {
                table.entry(home).or_default().draw += 1;
                table.entry(away).or_default().draw += 1;
            }
            _ => {}
        }
    }
    let mut rows: Vec<(&str, Record)> = table.into_iter().collect();
    rows.sort_by(|(an, a), (bn, b)| b.points().cmp(&a.points()).then_with(|| an.cmp(bn)));
    let mut out = vec![format!("{:<31}| MP |  W |  D |  L |  P", "Team")];
    for (name, r) in rows {
        out.push(format!(
            "{:<31}| {:>2} | {:>2} | {:>2} | {:>2} | {:>2}",
            name,
            r.played(),
            r.win,
            r.draw,
            r.loss,
            r.points()
        ));
    }
    out.join("\n")
}

fn main() {
    println!("{}", tally(""));
    let input = "Allegoric Alaskans;Blithering Badgers;win\n\
                 Devastating Donkeys;Courageous Californians;draw\n\
                 Devastating Donkeys;Allegoric Alaskans;win\n\
                 Courageous Californians;Blithering Badgers;loss\n\
                 Blithering Badgers;Devastating Donkeys;loss\n\
                 Allegoric Alaskans;Courageous Californians;win\n\
                 bad line\n\
                 Allegoric Alaskans;Devastating Donkeys;tie";
    println!("{}", tally(input));
}
