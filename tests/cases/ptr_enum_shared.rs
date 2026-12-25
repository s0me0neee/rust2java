use std::cell::{Cell, RefCell}; use std::rc::Rc; use std::sync::{Arc, Mutex};
#[derive(Debug, Clone, Copy, PartialEq)] enum Lamp { On(u8), Off }
impl Lamp { fn toggle(&mut self) { *self = match self { Lamp::On(_) => Lamp::Off, Lamp::Off => Lamp::On(1) }; } fn dim(&mut self) { if let Lamp::On(n) = self { *n += 5; } } }
struct Room { lamp: RefCell<Lamp>, c: Cell<Lamp> }
trait Tick { fn tick(&mut self) -> u8; fn twice(&mut self) -> u8 { self.tick() + self.tick() } }
struct Clock { lamp: Lamp } impl Tick for Clock { fn tick(&mut self) -> u8 { self.lamp.toggle(); self.lamp.dim(); match self.lamp { Lamp::On(n) => n, Lamp::Off => 0 } } }
fn main() {
    let r = Room { lamp: RefCell::new(Lamp::Off), c: Cell::new(Lamp::Off) }; r.lamp.borrow_mut().toggle(); r.lamp.borrow_mut().dim(); println!("{:?}", r.lamp.borrow()); *r.lamp.borrow_mut() = Lamp::Off; r.c.set(Lamp::On(3)); println!("{:?} {:?}", r.lamp.borrow(), r.c.get());
    let s = Rc::new(RefCell::new(Lamp::Off)); let t = Rc::clone(&s); t.borrow_mut().toggle(); s.borrow_mut().dim(); println!("{:?}", t.borrow());
    let m = Arc::new(Mutex::new(Lamp::Off)); { let mut g = m.lock().unwrap(); g.toggle(); *g = Lamp::On(9); } println!("{:?}", *m.lock().unwrap());
    let mut c = Clock { lamp: Lamp::Off }; println!("{}", c.twice()); let mut b: Box<dyn Tick> = Box::new(c); println!("{}", b.tick());
    let mut l = Lamp::Off; let mut f = || l.toggle(); f(); f(); f(); println!("{l:?}");
}
