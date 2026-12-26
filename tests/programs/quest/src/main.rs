mod command;
mod player;
mod world;

use command::Command;
use player::Player;
use std::io::{self, BufRead, Write};
use std::process;
use world::{Direction, World};

enum Turn {
    Say(String),
    Won,
    Quit,
}

struct Game {
    world: World,
    player: Player,
    turns: u32,
}

impl Game {
    fn new() -> Self {
        let world = World::load(world::MAP).unwrap_or_else(|e| {
            println!("broken map: {e}");
            process::exit(2)
        });
        let start = world.start();
        Game { world, player: Player::new("hero", start), turns: 0 }
    }

    fn look(&self) -> String {
        let room = self.world.room(self.player.room);
        let mut text = format!("{}: {}", room.name, room.description);
        if !room.items.is_empty() {
            let names: Vec<_> = room.items.iter().map(|i| i.name.as_str()).collect();
            text.push_str(&format!("\n  you see: {}", names.join(", ")));
        }
        let exits: Vec<String> = room.exits().map(|(d, _)| d.to_string()).collect();
        text + "\n  exits: " + &exits.join(" ")
    }

    fn go(&mut self, d: Direction) -> Turn {
        let room = self.world.room(self.player.room);
        let Some(exit) = room.exit(d) else {
            return Turn::Say(format!("you can't go {d}"));
        };
        if let Some(key) = &exit.key {
            if !self.player.has(key) {
                return Turn::Say(format!("the way {d} is locked; you need a {key}"));
            }
        }
        self.player.room = exit.to;
        if self.world.room(exit.to).goal { Turn::Won } else { Turn::Say(self.look()) }
    }

    fn turn(&mut self, line: &str) -> Turn {
        let command = match line.parse::<Command>() {
            Ok(c) => c,
            Err(e) => return Turn::Say(e.to_string()),
        };
        self.turns += 1;
        match command {
            Command::Look => Turn::Say(self.look()),
            Command::Go(d) => self.go(d),
            Command::Take(what) => {
                let room = self.world.room_mut(self.player.room);
                match room.take(&what) {
                    Some(item) => match self.player.pick_up(item) {
                        Ok(weight) => Turn::Say(format!("taken; you carry {weight}")),
                        Err(item) => {
                            let text = format!("{} is too heavy", item.name);
                            room.items.push(item);
                            Turn::Say(text)
                        }
                    },
                    None => Turn::Say(format!("there is no {what} here")),
                }
            }
            Command::Drop(what) => match self.player.put_down(&what) {
                Some(item) => {
                    self.world.room_mut(self.player.room).items.push(item);
                    Turn::Say("dropped".to_string())
                }
                None => Turn::Say(format!("you have no {what}")),
            },
            Command::Inventory => Turn::Say(self.player.to_string()),
            Command::Quit => Turn::Quit,
        }
    }
}

fn main() -> io::Result<()> {
    let mut game = Game::new();
    let stdout = io::stdout();
    let mut out = stdout.lock();
    writeln!(out, "{}", game.look())?;
    for line in io::stdin().lock().lines() {
        let line = line?;
        writeln!(out, "> {line}")?;
        match game.turn(&line) {
            Turn::Say(text) => writeln!(out, "{text}")?,
            Turn::Won => {
                writeln!(out, "you escaped in {} turns with {:?}", game.turns, game.player.item_names())?;
                return Ok(());
            }
            Turn::Quit => break,
        }
    }
    writeln!(out, "bye")?;
    out.flush()?;
    process::exit(1);
}
