pub const UNIT: usize = 50_000;

#[derive(Debug, Clone)]
pub struct Lot {
    pub id: usize,
    pub count: usize,
    pub price: usize,
}

impl Lot {
    pub fn new(id: usize, count: usize) -> Self {
        Lot {
            id,
            count,
            price: count * UNIT,
        }
    }

    pub fn worth(&self) -> usize {
        self.count * self.price
    }
}

#[derive(Default)]
pub struct Ledger {
    pub lots: Vec<Lot>,
    pub total: usize,
    pub largest: Option<usize>,
}

impl Ledger {
    pub fn add(&mut self, lot: Lot) -> usize {
        let worth = lot.worth();
        self.total += worth;
        self.largest = Some(self.largest.map_or(worth, |l| l.max(worth)));
        self.lots.push(lot);
        self.lots.len() - 1
    }
}
