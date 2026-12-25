use std::collections::BTreeSet;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Direction {
    Up,
    Down,
}

#[derive(Debug, Clone, PartialEq)]
enum State {
    Idle,
    Moving { dir: Direction, to: i32 },
    DoorsOpen { ticks_left: u8, resume: Option<Direction> },
    Broken(String),
}

#[derive(Debug)]
enum Event {
    Call(i32),
    Tick,
    Fault(&'static str),
    Repair,
}

struct Elevator {
    floor: i32,
    state: State,
    queue: BTreeSet<i32>,
    travelled: u32,
}

impl Direction {
    fn step(self) -> i32 {
        match self {
            Direction::Up => 1,
            Direction::Down => -1,
        }
    }

    fn flip(self) -> Self {
        if self == Self::Up { Self::Down } else { Self::Up }
    }
}

impl fmt::Display for State {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            State::Idle => write!(f, "idle"),
            State::Moving { dir: Direction::Up, to } => write!(f, "^{to}"),
            State::Moving { dir: Direction::Down, to } => write!(f, "v{to}"),
            State::DoorsOpen { ticks_left, .. } => write!(f, "open({ticks_left})"),
            State::Broken(why) => write!(f, "BROKEN[{why}]"),
        }
    }
}

impl Elevator {
    fn new(floor: i32) -> Self {
        Elevator { floor, state: State::Idle, queue: BTreeSet::new(), travelled: 0 }
    }

    fn next_stop(&self, dir: Direction) -> Option<i32> {
        match dir {
            Direction::Up => self.queue.range(self.floor + 1..).next().copied(),
            Direction::Down => self.queue.range(..self.floor).next_back().copied(),
        }
    }

    fn choose(&self, preferred: Option<Direction>) -> State {
        let first = preferred.unwrap_or(Direction::Up);
        for dir in [first, first.flip()] {
            if let Some(to) = self.next_stop(dir) {
                return State::Moving { dir, to };
            }
        }
        State::Idle
    }

    fn handle(&mut self, event: Event) {
        let state = std::mem::replace(&mut self.state, State::Idle);
        self.state = match (state, event) {
            (State::Broken(_), Event::Repair) => self.choose(None),
            (broken @ State::Broken(_), Event::Tick | Event::Fault(_)) => broken,
            (_, Event::Fault(why)) => State::Broken(why.to_uppercase()),
            (state, Event::Call(floor)) => {
                if floor == self.floor && !matches!(state, State::Moving { .. } | State::Broken(_)) {
                    State::DoorsOpen { ticks_left: 2, resume: None }
                } else {
                    self.queue.insert(floor);
                    match state {
                        State::Idle => self.choose(None),
                        State::Moving { dir, .. } => State::Moving { dir, to: self.next_stop(dir).unwrap() },
                        other => other,
                    }
                }
            }
            (State::Moving { dir, to }, Event::Tick) => {
                self.floor += dir.step();
                self.travelled += 1;
                if self.floor == to {
                    self.queue.remove(&to);
                    State::DoorsOpen { ticks_left: 2, resume: Some(dir) }
                } else {
                    State::Moving { dir, to }
                }
            }
            (State::DoorsOpen { ticks_left: 1, resume }, Event::Tick) => self.choose(resume),
            (State::DoorsOpen { ticks_left, resume }, Event::Tick) => State::DoorsOpen { ticks_left: ticks_left - 1, resume },
            (state, Event::Repair) | (state @ State::Idle, Event::Tick) => state,
        };
    }
}

fn main() {
    let mut lift = Elevator::new(0);
    let script: Vec<(u32, Event)> = vec![
        (0, Event::Call(3)),
        (1, Event::Call(5)),
        (1, Event::Call(-1)),
        (2, Event::Call(2)),
        (9, Event::Fault("cable")),
        (11, Event::Call(4)),
        (12, Event::Repair),
        (30, Event::Repair),
    ];
    let mut script = script.into_iter().peekable();
    let mut trail = String::new();
    for t in 0..34 {
        while let Some((_, event)) = script.next_if(|(at, _)| *at == t) {
            println!("t={t:<2} {event:?}");
            lift.handle(event);
        }
        lift.handle(Event::Tick);
        if t % 4 == 0 {
            println!("t={t:<2} floor {:>2} {:<12} queue {:?}", lift.floor, lift.state.to_string(), lift.queue);
        }
        trail.push_str(&lift.floor.to_string());
        trail.push(if lift.state == State::Idle { '.' } else { ' ' });
    }
    println!("{trail}");
    println!("travelled {} final {:?}", lift.travelled, lift.state);
}
