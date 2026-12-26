use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::error::Error;
use std::fmt;
use std::process::ExitCode;

#[derive(Debug, Clone, PartialEq, Eq)]
struct Job {
    name: String,
    cost: u32,
    needs: Vec<String>,
}

#[derive(Debug)]
enum PlanError {
    Parse { line: usize, source: Box<dyn Error> },
    Unknown { job: String, need: String },
    Cycle(BTreeSet<String>),
}

impl fmt::Display for PlanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PlanError::Parse { line, source } => write!(f, "line {line}: {source}"),
            PlanError::Unknown { job, need } => write!(f, "{job} needs {need}, which is not defined"),
            PlanError::Cycle(jobs) => {
                write!(f, "cycle among ")?;
                f.debug_set().entries(jobs).finish()
            }
        }
    }
}

impl Error for PlanError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            PlanError::Parse { source, .. } => Some(source.as_ref()),
            _ => None,
        }
    }
}

fn parse_job(line: &str) -> Result<Job, Box<dyn Error>> {
    let (head, needs) = line.split_once(':').unwrap_or((line, ""));
    let mut words = head.split_whitespace();
    let name = words.next().ok_or("missing job name")?.to_string();
    let cost = words.next().ok_or_else(|| format!("{name} has no cost"))?.parse()?;
    if words.next().is_some() {
        return Err("too many fields".into());
    }
    Ok(Job { name, cost, needs: needs.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect() })
}

struct Plan {
    jobs: BTreeMap<String, Job>,
    levels: Vec<Vec<String>>,
}

impl Plan {
    fn parse(text: &str) -> Result<Plan, PlanError> {
        let jobs = text
            .lines()
            .enumerate()
            .filter(|(_, l)| !l.trim_start().starts_with('#') && !l.trim().is_empty())
            .map(|(i, l)| match parse_job(l) {
                Ok(j) => Ok((j.name.clone(), j)),
                Err(source) => Err(PlanError::Parse { line: i + 1, source }),
            })
            .collect::<Result<BTreeMap<_, _>, _>>()?;
        for job in jobs.values() {
            for need in &job.needs {
                if !jobs.contains_key(need) {
                    return Err(PlanError::Unknown { job: job.name.clone(), need: need.clone() });
                }
            }
        }
        let levels = Self::levels(&jobs)?;
        Ok(Plan { jobs, levels })
    }

    fn levels(jobs: &BTreeMap<String, Job>) -> Result<Vec<Vec<String>>, PlanError> {
        let mut waiting: HashMap<&str, usize> = jobs.values().map(|j| (j.name.as_str(), j.needs.len())).collect();
        let mut ready: VecDeque<&str> = jobs.values().filter(|j| j.needs.is_empty()).map(|j| j.name.as_str()).collect();
        let mut levels = Vec::new();
        let mut placed = 0;
        while !ready.is_empty() {
            let level: Vec<&str> = ready.drain(..).collect();
            placed += level.len();
            for job in jobs.values() {
                let freed = job.needs.iter().filter(|n| level.contains(&n.as_str())).count();
                if freed > 0 {
                    let left = waiting.get_mut(job.name.as_str()).unwrap();
                    *left -= freed;
                    if *left == 0 {
                        ready.push_back(&job.name);
                    }
                }
            }
            levels.push(level.into_iter().map(String::from).collect());
        }
        if placed < jobs.len() {
            let stuck = waiting.into_iter().filter(|&(_, n)| n > 0).map(|(j, _)| j.to_string()).collect();
            return Err(PlanError::Cycle(stuck));
        }
        Ok(levels)
    }

    fn finish_times(&self) -> BTreeMap<&str, u32> {
        let mut times: BTreeMap<&str, u32> = BTreeMap::new();
        for name in self.levels.iter().flatten() {
            let job = &self.jobs[name];
            let start = job.needs.iter().map(|n| times[n.as_str()]).max().unwrap_or(0);
            times.insert(name, start + job.cost);
        }
        times
    }

    fn critical_path(&self) -> Vec<&str> {
        let times = self.finish_times();
        let mut path = Vec::new();
        let mut current = times.iter().max_by_key(|(name, t)| (**t, std::cmp::Reverse(**name))).map(|(n, _)| *n);
        while let Some(name) = current {
            path.push(name);
            current = self.jobs[name].needs.iter().map(String::as_str).max_by_key(|n| times[n]);
        }
        path.reverse();
        path
    }
}

const BUILD: &str = "\
# the build
fetch 3
configure 1: fetch
compile 10: configure
docs 4: fetch
test 6: compile
package 2: compile, docs, test
";

fn main() -> ExitCode {
    let mut failures = 0u8;
    for text in [BUILD, "a 1: b\nb 2: c\nc 3: b\nd 4", "a x", "a 1 2", "a 1: zed", "\n  \nlonely"] {
        match Plan::parse(text) {
            Ok(plan) => {
                for (i, level) in plan.levels.iter().enumerate() {
                    println!("{i}: {}", level.join(" "));
                }
                println!("{:?}", plan.finish_times());
                println!("critical: {}", plan.critical_path().join(" -> "));
            }
            Err(e) => {
                failures += 1;
                println!("error: {e}{}", if e.source().is_some() { " (with a cause)" } else { "" });
            }
        }
    }
    if failures == 0 { ExitCode::SUCCESS } else { ExitCode::from(failures) }
}
