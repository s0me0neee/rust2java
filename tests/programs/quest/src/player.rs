use crate::world::{Item, RoomId};
use std::fmt;

pub struct Player {
    pub name: String,
    pub room: RoomId,
    bag: Vec<Item>,
}

impl Player {
    const LIMIT: u32 = 10;

    pub fn new(name: impl Into<String>, room: RoomId) -> Self {
        Player { name: name.into(), room, bag: Vec::new() }
    }

    fn load(&self) -> u32 {
        self.bag.iter().map(|i| i.weight).sum()
    }

    pub fn has(&self, name: &str) -> bool {
        self.bag.iter().any(|i| i.name == name)
    }

    pub fn pick_up(&mut self, item: Item) -> Result<u32, Item> {
        if self.load() + item.weight > Self::LIMIT {
            return Err(item);
        }
        self.bag.push(item);
        self.bag.sort_by(|a, b| b.weight.cmp(&a.weight).then_with(|| a.name.cmp(&b.name)));
        Ok(self.load())
    }

    pub fn put_down(&mut self, name: &str) -> Option<Item> {
        let i = self.bag.iter().position(|item| item.name == name)?;
        Some(self.bag.remove(i))
    }

    pub fn item_names(&self) -> Vec<&str> {
        self.bag.iter().map(|i| i.name.as_ref()).collect()
    }
}

impl fmt::Display for Player {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} carries {}/{}", self.name, self.load(), Player::LIMIT)?;
        for Item { name, weight } in &self.bag {
            write!(f, "\n  {name:<8}{weight:>3}")?;
        }
        Ok(())
    }
}
