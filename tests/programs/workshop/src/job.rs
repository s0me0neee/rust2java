// An enum changed in place from other modules, and one only this module changes.
#[derive(Debug, Clone, PartialEq)]
pub enum Job {
    Queued { priority: u32 },
    Running(String, u32),
    Finished,
}

impl Job {
    pub fn advance(&mut self, worker: &str) -> bool {
        match self {
            Job::Queued { priority } if *priority == 0 => {
                *self = Job::Finished;
                false
            }
            Job::Queued { priority } => {
                *self = Job::Running(worker.to_string(), *priority);
                true
            }
            Job::Running(_, left) => {
                *left -= 1;
                if *left == 0 {
                    *self = Job::Finished;
                }
                true
            }
            Job::Finished => false,
        }
    }
}

pub fn rename(job: &mut Job, to: &str) {
    if let Job::Running(who, _) = job {
        who.clear();
        who.push_str(to);
    }
}
