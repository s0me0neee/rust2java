mod config;
mod record;
mod report;
mod stages;

use config::Config;
use record::Record;
use report::Report;
use stages::{build, Stage, StageError};
use std::process::exit;

const CONFIG: &str = include_str!("../pipeline.conf");

const INPUT: &[(&str, f64, &[&str])] = &[
    ("alpha", 3.5, &["x", "y"]),
    ("beta", -1.0, &["y"]),
    ("gamma", 12.25, &[]),
    ("delta", 7.0, &["z", "x"]),
    ("eps", 0.5, &["x"]),
    ("alpha", 4.5, &["w"]),
];

fn process(stages: &mut [Box<dyn Stage>], input: Vec<Record>) -> Result<Vec<Record>, StageError> {
    stages.iter_mut().try_fold(input, |records, stage| {
        let before = records.len();
        let out = stage.run(records)?;
        println!("{:<10} {before} -> {}", stage.name(), out.len());
        Ok(out)
    })
}

fn main() {
    let config = match Config::parse(CONFIG) {
        Ok(c) => c,
        Err(e) => {
            println!("config: {e}");
            exit(3);
        }
    };
    let input: Vec<Record> = INPUT.iter().map(|&(name, value, tags)| Record::new(name, value).with_tags(tags)).collect();
    let mut code = 0;
    for (name, section) in config.sections() {
        println!("== {name}");
        let stages: Result<Vec<_>, _> = section.iter().map(|(k, v)| build(k, v)).collect();
        let result = stages.and_then(|mut s| process(&mut s, input.clone()));
        match result {
            Ok(records) => {
                let report: Report = records.iter().collect();
                records.iter().for_each(|r| println!("{r}"));
                println!("{report}");
            }
            Err(e) => {
                code += 1;
                println!("failed: {e}");
            }
        }
    }
    exit(code);
}
