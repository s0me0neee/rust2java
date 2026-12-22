use std::fmt;

trait Describe {
    fn describe(&self) -> String;
}

macro_rules! impl_describe {
    ($($t:ty => $label:expr),* $(,)?) => {
        $(impl Describe for $t {
            fn describe(&self) -> String {
                format!("{} {}", $label, self)
            }
        })*
    };
}

impl_describe!(i32 => "int", f64 => "float", String => "text");

macro_rules! shape {
    ($name:ident { $($field:ident),* } area = $area:expr) => {
        #[derive(Debug)]
        struct $name { $($field: f64),* }
        impl $name {
            fn area(&self) -> f64 {
                let $name { $($field),* } = self;
                $area
            }
        }
    };
}

shape!(Rect { w, h } area = w * h);
shape!(Circle { r } area = 3.0 * r * r);

macro_rules! newtype {
    ($name:ident($inner:ty)) => {
        #[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
        struct $name($inner);
        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
                write!(f, "{}{}", self.0, stringify!($name).to_lowercase())
            }
        }
    };
}

newtype!(Meters(f64));
newtype!(Secs(u32));

fn main() {
    println!("{}", 5.describe());
    println!("{}", 2.5.describe());
    println!("{}", String::from("hi").describe());
    let r = Rect { w: 2.0, h: 3.5 };
    let c = Circle { r: 2.0 };
    println!("{:?} {} / {:?} {}", r, r.area(), c, c.area());
    let d = Meters(12.5);
    let t = Secs(4);
    println!("{d} in {t}: {} {}", d.0 / t.0 as f64, d > Meters(3.0));
}
