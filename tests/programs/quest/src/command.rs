use crate::world::Direction;
use std::fmt;
use std::str::FromStr;

#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    Look,
    Go(Direction),
    Take(String),
    Drop(String),
    Inventory,
    Quit,
}

#[derive(Debug)]
pub enum CommandError {
    Empty,
    Unknown(String),
    NeedsObject(&'static str),
}

impl fmt::Display for CommandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("say something"),
            Self::Unknown(w) => write!(f, "I don't know how to {w:?}"),
            Self::NeedsObject(verb) => write!(f, "{verb} what?"),
        }
    }
}

impl FromStr for Command {
    type Err = CommandError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let lower = s.trim().to_lowercase();
        let (verb, rest) = match lower.split_once(char::is_whitespace) {
            Some((v, r)) => (v, r.trim()),
            None => (lower.as_str(), ""),
        };
        let object = |verb: &'static str| {
            if rest.is_empty() { Err(CommandError::NeedsObject(verb)) } else { Ok(rest.to_string()) }
        };
        if let Ok(d) = Direction::try_from(verb) {
            return Ok(Command::Go(d));
        }
        match verb {
            "" => Err(CommandError::Empty),
            "look" | "l" => Ok(Command::Look),
            "go" => object("go").and_then(|o| Direction::try_from(o.as_str()).map(Command::Go).map_err(CommandError::Unknown)),
            "take" | "get" => object("take").map(Command::Take),
            "drop" => Ok(Command::Drop(object("drop")?)),
            "inventory" | "i" => Ok(Command::Inventory),
            "quit" | "exit" => Ok(Command::Quit),
            _ => Err(CommandError::Unknown(lower)),
        }
    }
}
