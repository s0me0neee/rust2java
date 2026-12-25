mod model;
mod util;
mod view;

use model::{Item, Status};
use util::{Label, first_or};
use view::Render;

impl Item {
    fn total(&self) -> f64 {
        self.price * self.qty as f64
    }
}

fn main() {
    let items = vec![Item::new("pen", 1.5, 4), Item::new("ink", 3.0, 2)];
    for it in &items {
        println!("{} {} {:.2}", it, it.render(), it.total());
    }
    println!(
        "{} {}",
        Status::Done(3).render(),
        Status::Open == Status::Open
    );
    println!("{:?}", Status::Done(1) == Status::Done(2));
    println!("{}", first_or::<String>(&[]).len());
    println!("{:?}", first_or(&[Item::new("a", 1.0, 1)]).name);
    println!("{}", util::apply3(|a, b, c| a + b * c));
    println!("{}", util::tag::<Item>());
}
