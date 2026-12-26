use std::collections::{BTreeMap, HashMap};

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
struct Sku(String);

impl From<&str> for Sku {
    fn from(s: &str) -> Self {
        Sku(s.to_uppercase())
    }
}

impl AsRef<str> for Sku {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone)]
struct Item {
    on_hand: u32,
    reserved: u32,
    price: f64,
}

impl Item {
    fn available(&self) -> u32 {
        self.on_hand.saturating_sub(self.reserved)
    }
}

#[derive(Debug)]
enum StockError {
    Unknown(Sku),
    Short { sku: Sku, wanted: u32, left: u32 },
}

struct Warehouse {
    items: BTreeMap<Sku, Item>,
    orders: HashMap<u32, Vec<(Sku, u32)>>,
    next_order: u32,
    on_low: Vec<Box<dyn Fn(&Sku, u32)>>,
}

impl Warehouse {
    fn new() -> Self {
        Warehouse { items: BTreeMap::new(), orders: HashMap::new(), next_order: 100, on_low: Vec::new() }
    }

    fn stock(&mut self, sku: impl Into<Sku>, count: u32, price: f64) -> &mut Self {
        let sku = sku.into();
        self.items
            .entry(sku)
            .and_modify(|i| {
                i.on_hand += count;
                i.price = price;
            })
            .or_insert_with(|| Item { on_hand: count, reserved: 0, price });
        self
    }

    fn reserve(&mut self, lines: &[(&str, u32)]) -> Result<u32, StockError> {
        let mut wanted: BTreeMap<Sku, u32> = BTreeMap::new();
        for &(sku, n) in lines {
            *wanted.entry(sku.into()).or_insert(0) += n;
        }
        for (sku, &n) in &wanted {
            let item = self.items.get(sku).ok_or_else(|| StockError::Unknown(sku.clone()))?;
            if item.available() < n {
                return Err(StockError::Short { sku: sku.clone(), wanted: n, left: item.available() });
            }
        }
        let order: Vec<(Sku, u32)> = wanted.into_iter().collect();
        for (sku, n) in &order {
            if let Some(item) = self.items.get_mut(sku) {
                item.reserved += n;
                if item.available() < 3 {
                    self.on_low.iter().for_each(|f| f(sku, item.available()));
                }
            }
        }
        let id = self.next_order;
        self.next_order += 1;
        self.orders.insert(id, order);
        Ok(id)
    }

    fn finish(&mut self, id: u32, ship: bool) -> Option<f64> {
        let lines = self.orders.remove(&id)?;
        let mut total = 0.0;
        for (sku, n) in lines {
            let item = self.items.get_mut(&sku)?;
            item.reserved -= n;
            if ship {
                item.on_hand -= n;
                total += item.price * n as f64;
            }
        }
        Some(total)
    }

    fn report(&self) {
        for (Sku(name), Item { on_hand, reserved, price }) in &self.items {
            println!("  {name:<7} {on_hand:>3} on hand, {reserved:>2} reserved @ {price:>6.2}");
        }
    }
}

fn main() {
    let mut w = Warehouse::new();
    w.stock("bolt", 50, 0.25).stock("nut", 40, 0.1).stock("gear", 5, 12.5);
    w.on_low.push(Box::new(|sku, left| println!("low stock: {} ({left} left)", sku.as_ref())));
    let mut open = vec![];
    for lines in [
        vec![("bolt", 10), ("nut", 10)],
        vec![("gear", 2), ("Gear", 1)],
        vec![("gear", 3)],
        vec![("widget", 1)],
        vec![("bolt", 39), ("bolt", 1)],
    ] {
        match w.reserve(&lines) {
            Ok(id) => {
                println!("order {id}: {} lines", lines.len());
                open.push(id);
            }
            Err(StockError::Unknown(Sku(s))) => println!("no such item {s}"),
            Err(e @ StockError::Short { .. }) => println!("{e:?}"),
        }
    }
    w.report();
    for (i, id) in open.iter().enumerate() {
        println!("{:?}", w.finish(*id, i != 1));
    }
    println!("{:?}", w.finish(100, true));
    w.stock("gear", 7, 11.0).report();
    let value: f64 = w.items.values().map(|i| f64::from(i.on_hand) * i.price).sum();
    println!("value {value:.2}, orders left {}", w.orders.len());
}
