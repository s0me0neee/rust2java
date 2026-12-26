use std::collections::{BTreeMap, HashMap};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Direction {
    North,
    East,
    South,
    West,
}

impl Direction {
    pub fn back(self) -> Self {
        use Direction::*;
        match self {
            North => South,
            South => North,
            East => West,
            West => East,
        }
    }
}

impl TryFrom<&str> for Direction {
    type Error = String;
    fn try_from(s: &str) -> Result<Self, String> {
        match s {
            "n" | "north" => Ok(Direction::North),
            "e" | "east" => Ok(Direction::East),
            "s" | "south" => Ok(Direction::South),
            "w" | "west" => Ok(Direction::West),
            other => Err(format!("go {other}")),
        }
    }
}

impl fmt::Display for Direction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", format!("{self:?}").to_lowercase())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RoomId(usize);

#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub name: String,
    pub weight: u32,
}

#[derive(Debug)]
pub struct Exit {
    pub to: RoomId,
    pub key: Option<String>,
}

#[derive(Debug, Default)]
pub struct Room {
    pub name: String,
    pub description: String,
    pub items: Vec<Item>,
    pub goal: bool,
    exits: BTreeMap<Direction, Exit>,
}

impl Room {
    pub fn exit(&self, d: Direction) -> Option<&Exit> {
        self.exits.get(&d)
    }

    pub fn exits(&self) -> impl Iterator<Item = (&Direction, &Exit)> {
        self.exits.iter()
    }

    pub fn take(&mut self, name: &str) -> Option<Item> {
        let at = self.items.iter().position(|i| i.name == name)?;
        Some(self.items.swap_remove(at))
    }
}

pub struct World {
    rooms: Vec<Room>,
}

pub const MAP: &str = "
room cell | a damp cell
  item spoon 1
  item anvil 12
room hall | a long hall
  item key 2
room yard | an open yard
  item cart 9
gate free
link cell east hall
link hall north yard
link yard east free with key
";

impl World {
    pub fn load(text: &str) -> Result<World, String> {
        let mut rooms: Vec<Room> = Vec::new();
        let mut ids: HashMap<&str, RoomId> = HashMap::new();
        for (n, line) in text.lines().enumerate() {
            let words: Vec<&str> = line.split_whitespace().collect();
            let bad = |what: &str| format!("line {}: {what}", n + 1);
            match words[..] {
                [] => {}
                ["room", name, "|", ..] => {
                    let description = line.split_once('|').map(|(_, d)| d.trim().to_string()).unwrap_or_default();
                    ids.insert(name, RoomId(rooms.len()));
                    rooms.push(Room { name: name.to_string(), description, ..Default::default() });
                }
                ["gate", name] => {
                    ids.insert(name, RoomId(rooms.len()));
                    rooms.push(Room { name: name.into(), goal: true, ..Room::default() });
                }
                ["item", name, weight] => {
                    let weight = weight.parse().map_err(|_| bad("weight"))?;
                    let room = rooms.last_mut().ok_or_else(|| bad("item outside a room"))?;
                    room.items.push(Item { name: name.to_string(), weight });
                }
                ["link", from, dir, to, ref rest @ ..] => {
                    let d = Direction::try_from(dir).map_err(|e| bad(&e))?;
                    let find = |r: &str| ids.get(r).copied().ok_or_else(|| bad(&format!("no room {r}")));
                    let (a, b) = (find(from)?, find(to)?);
                    let key = match rest {
                        ["with", key] => Some(key.to_string()),
                        _ => None,
                    };
                    rooms[a.0].exits.insert(d, Exit { to: b, key: key.clone() });
                    rooms[b.0].exits.insert(d.back(), Exit { to: a, key });
                }
                _ => return Err(bad("unknown entry")),
            }
        }
        if rooms.is_empty() { Err("no rooms".to_string()) } else { Ok(World { rooms }) }
    }

    pub fn start(&self) -> RoomId {
        RoomId(0)
    }

    pub fn room(&self, id: RoomId) -> &Room {
        &self.rooms[id.0]
    }

    pub fn room_mut(&mut self, id: RoomId) -> &mut Room {
        &mut self.rooms[id.0]
    }
}
