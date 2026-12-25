use std::fmt;
fn area() -> f64 {
    #[derive(Debug, Clone)]
    struct Sq {
        s: f64,
    }
    impl Sq {
        fn new(s: f64) -> Self {
            Sq { s }
        }
        fn grow(&mut self) {
            self.s += 1.0;
        }
    }
    trait Area {
        fn area(&self) -> f64;
    }
    impl Area for Sq {
        fn area(&self) -> f64 {
            self.s * self.s
        }
    }
    let mut q = Sq::new(2.0);
    q.grow();
    println!("{:?}", q.clone());
    q.area()
}
fn name(i: u8) -> String {
    enum Kind {
        Small,
        Big(u8),
    }
    impl fmt::Display for Kind {
        fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
            match self {
                Kind::Small => write!(f, "small"),
                Kind::Big(n) => write!(f, "big{n}"),
            }
        }
    }
    const LIMIT: u8 = 10;
    let k = if i < LIMIT { Kind::Small } else { Kind::Big(i) };
    k.to_string()
}
fn main() {
    println!("{}", area());
    println!("{} {}", name(3), name(30));
    fn helper(x: i32) -> i32 {
        x * 2
    }
    println!("{}", helper(4));
}
