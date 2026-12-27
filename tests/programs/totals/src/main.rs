mod model;
mod stats;

use model::{Ledger, Lot, UNIT};
use stats::{by_parity, running, split};

fn main() {
    let mut ledger = Ledger::default();
    let mut last = 0;
    for (id, count) in [300, 7, 450, 200].into_iter().enumerate() {
        last = ledger.add(Lot::new(id, count));
    }
    println!("{} {:?}", ledger.total, ledger.largest);
    println!("{} {}", last, ledger.lots[last].worth());
    println!("{:?}", by_parity(&ledger.lots));
    println!("{:?}", running(&ledger));
    let (each, rest) = split(ledger.total, 7);
    println!("{each} {rest} {}", UNIT * UNIT);
    for l in ledger.lots.iter().filter(|l| l.worth() > 4_000_000_000) {
        println!("{} {}", l.id, "*".repeat(l.worth() / 2_000_000_000));
    }
}
