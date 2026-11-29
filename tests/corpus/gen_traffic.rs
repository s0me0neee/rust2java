#[derive(Debug, Clone, Copy, PartialEq)]
enum Light {
    Red { secs: u32 },
    Green { secs: u32 },
    Yellow,
    Off,
}

#[derive(Debug)]
enum Event {
    Tick(u32),
    Fault(String),
    Reset,
}

impl Light {
    fn next(self) -> Self {
        match self {
            Light::Red { .. } => Light::Green { secs: 30 },
            Light::Green { .. } => Light::Yellow,
            Light::Yellow => Light::Red { secs: 20 },
            Light::Off => Light::Off,
        }
    }

    fn on_event(self, ev: &Event) -> Self {
        match (self, ev) {
            (_, Event::Fault(_)) => Light::Off,
            (Light::Off, Event::Reset) => Light::Red { secs: 20 },
            (Light::Red { secs }, Event::Tick(t)) if *t < secs => Light::Red { secs: secs - t },
            (Light::Green { secs }, Event::Tick(t)) if *t < secs => Light::Green { secs: secs - t },
            (Light::Off, Event::Tick(_)) => Light::Off,
            (l, Event::Tick(_)) => l.next(),
            (l, Event::Reset) => l,
        }
    }

    fn can_go(&self) -> bool {
        matches!(self, Light::Green { .. } | Light::Yellow)
    }
}

fn parse_event(s: &str) -> Option<Event> {
    let (kind, arg) = s.split_once(':').unwrap_or((s, ""));
    let ev = match kind {
        "tick" => Event::Tick(arg.parse().ok()?),
        "fault" => Event::Fault(arg.to_string()),
        "reset" => Event::Reset,
        _ => return None,
    };
    Some(ev)
}

fn main() {
    let mut light = Light::Red { secs: 20 };
    let mut history = vec![light];
    for raw in ["tick:5", "tick:15", "tick:10", "bogus", "tick:x", "tick:25", "tick:1", "fault:bulb", "tick:3", "reset", "tick:21"] {
        let Some(ev) = parse_event(raw) else {
            println!("skip {:?}", raw);
            continue;
        };
        light = light.on_event(&ev);
        let note = if let Event::Fault(why) = &ev { format!(" ({})", why) } else { String::new() };
        println!("{:<10} -> {:?}{} go={}", raw, light, note, light.can_go());
        history.push(light);
    }
    let greens = history.iter().filter(|l| matches!(l, Light::Green { secs } if *secs > 10)).count();
    let changes = history.windows(2).filter(|w| std::mem::discriminant(&w[0]) != std::mem::discriminant(&w[1])).count();
    println!("long greens={} changes={} final_off={}", greens, changes, light == Light::Off);
}
