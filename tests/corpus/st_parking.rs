use std::collections::HashMap;
use std::fmt::{self, Display};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Size {
    Small,
    Medium,
    Large,
}

trait Vehicle {
    fn plate(&self) -> &str;
    fn size(&self) -> Size;
    fn rate(&self) -> u32 {
        match self.size() {
            Size::Small => 100,
            Size::Medium => 250,
            Size::Large => 600,
        }
    }
}

struct Motorbike {
    plate: String,
}

struct Car {
    plate: String,
    electric: bool,
}

struct Truck {
    plate: String,
    axles: u8,
}

impl Vehicle for Motorbike {
    fn plate(&self) -> &str {
        &self.plate
    }
    fn size(&self) -> Size {
        Size::Small
    }
}

impl Vehicle for Car {
    fn plate(&self) -> &str {
        &self.plate
    }
    fn size(&self) -> Size {
        Size::Medium
    }
    fn rate(&self) -> u32 {
        if self.electric { 200 } else { 250 }
    }
}

impl Vehicle for Truck {
    fn plate(&self) -> &str {
        self.plate.as_str()
    }
    fn size(&self) -> Size {
        Size::Large
    }
    fn rate(&self) -> u32 {
        400 + 50 * u32::from(self.axles)
    }
}

struct Spot {
    size: Size,
    vehicle: Option<Box<dyn Vehicle>>,
    since: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct SpotId {
    floor: usize,
    number: usize,
}

impl Display for SpotId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{:02}", (b'A' + self.floor as u8) as char, self.number)
    }
}

struct Garage {
    floors: Vec<Vec<Spot>>,
    by_plate: HashMap<String, SpotId>,
    income: u32,
}

impl Garage {
    fn new(layout: &[&[(Size, usize)]]) -> Garage {
        let floors = layout
            .iter()
            .map(|floor| {
                floor
                    .iter()
                    .flat_map(|&(size, n)| (0..n).map(move |_| Spot { size, vehicle: None, since: 0 }))
                    .collect()
            })
            .collect();
        Garage { floors, by_plate: HashMap::new(), income: 0 }
    }

    fn park(&mut self, vehicle: Box<dyn Vehicle>, now: u32) -> Result<SpotId, Box<dyn Vehicle>> {
        let need = vehicle.size();
        let found = self
            .floors
            .iter()
            .enumerate()
            .flat_map(|(f, spots)| spots.iter().enumerate().map(move |(n, s)| (SpotId { floor: f, number: n }, s)))
            .filter(|(_, s)| s.vehicle.is_none() && s.size >= need)
            .min_by_key(|(id, s)| (s.size, id.floor, id.number))
            .map(|(id, _)| id);
        let Some(id) = found else {
            return Err(vehicle);
        };
        self.by_plate.insert(vehicle.plate().to_string(), id);
        let spot = &mut self.floors[id.floor][id.number];
        spot.vehicle = Some(vehicle);
        spot.since = now;
        Ok(id)
    }

    fn leave(&mut self, plate: &str, now: u32) -> Option<u32> {
        let id = self.by_plate.remove(plate)?;
        let spot = &mut self.floors[id.floor][id.number];
        let vehicle = spot.vehicle.take()?;
        let hours = (now - spot.since).div_ceil(60).max(1);
        let fee = hours * vehicle.rate();
        self.income += fee;
        Some(fee)
    }

    fn free(&self) -> HashMap<Size, usize> {
        let mut counts = HashMap::new();
        for spot in self.floors.iter().flatten().filter(|s| s.vehicle.is_none()) {
            *counts.entry(spot.size).or_default() += 1;
        }
        counts
    }
}

fn main() {
    let mut g = Garage::new(&[&[(Size::Small, 1), (Size::Medium, 2)], &[(Size::Medium, 1), (Size::Large, 1)]]);
    let arrivals: Vec<(u32, Box<dyn Vehicle>)> = vec![
        (0, Box::new(Motorbike { plate: "M-1".into() })),
        (5, Box::new(Car { plate: "C-1".into(), electric: true })),
        (9, Box::new(Truck { plate: "T-1".into(), axles: 3 })),
        (10, Box::new(Motorbike { plate: "M-2".into() })),
        (12, Box::new(Truck { plate: "T-2".into(), axles: 2 })),
        (20, Box::new(Car { plate: "C-2".into(), electric: false })),
        (21, Box::new(Car { plate: "C-3".into(), electric: false })),
    ];
    for (t, v) in arrivals {
        match g.park(v, t) {
            Ok(id) => println!("t={t:<3} parked at {id}"),
            Err(v) => println!("t={t:<3} no room for {} ({:?})", v.plate(), v.size()),
        }
    }
    let free = g.free();
    println!("{:?} {:?}", free.get(&Size::Small), free.get(&Size::Large));
    for (plate, t) in [("C-1", 65), ("T-1", 131), ("M-1", 30), ("C-1", 70), ("X", 1)] {
        match g.leave(plate, t) {
            Some(fee) => println!("{plate} pays {}.{:02}", fee / 100, fee % 100),
            None => println!("{plate} is not here"),
        }
    }
    let mut free: Vec<_> = g.free().into_iter().collect();
    free.sort();
    println!("{free:?} income {}", g.income);
}
