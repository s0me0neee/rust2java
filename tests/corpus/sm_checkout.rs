// Typestate builder plus an order state machine with validated transitions.
use std::collections::VecDeque;
use std::marker::PhantomData;

struct NoAddress;
struct HasAddress;

struct OrderBuilder<S> {
    items: Vec<Item>,
    address: Option<String>,
    _state: PhantomData<S>,
}

#[derive(Debug, Clone, PartialEq)]
struct Item {
    sku: &'static str,
    qty: u32,
    cents: u64,
}

impl OrderBuilder<NoAddress> {
    fn new() -> Self {
        OrderBuilder { items: Vec::new(), address: None, _state: PhantomData }
    }

    fn ship_to(self, address: &str) -> OrderBuilder<HasAddress> {
        OrderBuilder { items: self.items, address: Some(address.to_owned()), _state: PhantomData }
    }
}

impl<S> OrderBuilder<S> {
    fn item(mut self, sku: &'static str, qty: u32, cents: u64) -> Self {
        match self.items.iter_mut().find(|i| i.sku == sku) {
            Some(existing) => existing.qty += qty,
            None => self.items.push(Item { sku, qty, cents }),
        }
        self
    }
}

impl OrderBuilder<HasAddress> {
    fn build(self, id: u32) -> Order {
        Order { id, items: self.items, address: self.address.unwrap(), status: Status::Placed, log: VecDeque::with_capacity(3) }
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Status {
    Placed,
    Paid { cents: u64 },
    Shipped { tracking: String },
    Delivered,
    Cancelled { reason: String, refund: u64 },
}

#[derive(Debug)]
struct Order {
    id: u32,
    items: Vec<Item>,
    address: String,
    status: Status,
    log: VecDeque<String>,
}

#[derive(Debug)]
enum TransitionError {
    Underpaid { missing: u64 },
    Invalid { from: Status, action: &'static str },
}

impl Order {
    fn total(&self) -> u64 {
        self.items.iter().map(|i| i.qty as u64 * i.cents).sum()
    }

    fn goto(&mut self, next: Status) {
        if self.log.len() == 3 {
            self.log.pop_front();
        }
        let old = std::mem::replace(&mut self.status, next);
        self.log.push_back(format!("{old:?} => {:?}", self.status));
    }

    fn pay(&mut self, cents: u64) -> Result<u64, TransitionError> {
        match &self.status {
            Status::Placed => {
                let total = self.total();
                let change = cents.checked_sub(total).ok_or_else(|| TransitionError::Underpaid { missing: total - cents })?;
                self.goto(Status::Paid { cents: total });
                Ok(change)
            }
            other => Err(TransitionError::Invalid { from: other.clone(), action: "pay" }),
        }
    }

    fn ship(&mut self) -> Result<&str, TransitionError> {
        let Status::Paid { .. } = self.status else {
            return Err(TransitionError::Invalid { from: self.status.clone(), action: "ship" });
        };
        self.goto(Status::Shipped { tracking: format!("TRK{:05}", self.id * 37) });
        match &self.status {
            Status::Shipped { tracking } => Ok(tracking),
            _ => unreachable!(),
        }
    }

    fn deliver(&mut self) -> Result<(), TransitionError> {
        if matches!(self.status, Status::Shipped { .. }) {
            self.goto(Status::Delivered);
            Ok(())
        } else {
            Err(TransitionError::Invalid { from: self.status.clone(), action: "deliver" })
        }
    }

    fn cancel(&mut self, reason: impl Into<String>) -> Result<u64, TransitionError> {
        let refund = match self.status {
            Status::Placed => 0,
            Status::Paid { cents } => cents,
            _ => return Err(TransitionError::Invalid { from: self.status.clone(), action: "cancel" }),
        };
        self.goto(Status::Cancelled { reason: reason.into(), refund });
        Ok(refund)
    }
}

fn report<T: std::fmt::Debug>(label: &str, r: Result<T, TransitionError>) {
    match r {
        Ok(v) => println!("{label}: {v:?}"),
        Err(TransitionError::Underpaid { missing }) => println!("{label}: need ${}.{:02} more", missing / 100, missing % 100),
        Err(TransitionError::Invalid { from, action }) => println!("{label}: cannot {action} from {from:?}"),
    }
}

fn main() {
    let mut order = OrderBuilder::new().item("pen", 3, 125).item("ink", 1, 899).ship_to("1 Main St").item("pen", 2, 125).build(7);
    println!("{:?}", order.items);
    println!("total {} to {}", order.total(), order.address);
    report("ship early", order.ship());
    report("pay short", order.pay(1000));
    report("pay", order.pay(2000));
    report("pay twice", order.pay(2000));
    report("ship", order.ship());
    report("cancel late", order.cancel("changed my mind"));
    report("deliver", order.deliver());
    for line in &order.log {
        println!("  {line}");
    }
    let mut second = OrderBuilder::new().ship_to("x").item("cup", 1, 500).build(8);
    second.pay(500).unwrap();
    report("cancel", second.cancel(String::from("broken")));
    println!("{second:#?}");
}
