#[derive(Debug, Clone, Default)]
pub struct Item {
    pub name: String,
    pub price: f64,
    pub qty: u32,
}

impl Item {
    pub fn new(name: &str, price: f64, qty: u32) -> Self {
        Item {
            name: name.to_string(),
            price,
            qty,
        }
    }
}

#[derive(Debug)]
pub enum Status {
    Open,
    Done(u32),
}
