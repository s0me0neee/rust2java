use library::geo::{Area, Pt};
use library::{Stack, geo, hello};
struct Sq(i32);
impl Area for Sq {
    fn area(&self) -> i32 {
        self.0 * self.0
    }
}
fn main() {
    println!("{} {}", library::hello("x"), Pt::new(3, -4).dist());
    println!("{}", hello("y"));
    let mut p = Pt::new(1, 2);
    let q = p.clone();
    p.x = 10;
    println!("{p:?} {q:?} {}", p == q);
    let mut s = Stack::new();
    s.push(p.clone());
    let mut t = s.top().unwrap();
    t.x = 0;
    println!("{:?} {t:?}", s.top());
    println!("{} {}", geo::total(&[&Sq(2), &p]), library::LIMIT);
}
