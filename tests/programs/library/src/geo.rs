pub trait Area {
    fn area(&self) -> i32;
}
#[derive(Debug, Clone, PartialEq)]
pub struct Pt {
    pub x: i32,
    pub y: i32,
}
impl Pt {
    pub fn new(x: i32, y: i32) -> Self {
        Pt { x, y }
    }
    pub fn dist(&self) -> i32 {
        self.x.abs() + self.y.abs()
    }
}
impl Area for Pt {
    fn area(&self) -> i32 {
        self.x * self.y
    }
}
pub fn total(xs: &[&dyn Area]) -> i32 {
    xs.iter().map(|a| a.area()).sum()
}
