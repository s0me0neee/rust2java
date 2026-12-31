use std::fmt;
enum Fault {
    Under { pc: usize, op: char },
    Zero(usize),
    Limit,
    Off,
}
impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Fault::Under { pc, op } => write!(f, "under at {pc} ({op:?})"),
            Fault::Zero(pc) => write!(f, "zero at {pc}"),
            Fault::Limit => f.pad("limit"),
            Fault::Off => f.pad("off"),
        }
    }
}
trait Named: fmt::Debug {
    fn tag(&self) -> String {
        format!("<{self:?}|{:?}>", self)
    }
}
#[derive(Debug)]
struct A(i32);
#[derive(Debug)]
enum B {
    X,
    Y { n: u8 },
}
impl Named for A {}
impl Named for B {}
trait Loud: fmt::Display {
    fn shout(&self) -> String {
        format!("{self}!").to_uppercase() + &format!("{}", self)
    }
}
impl Loud for Fault {}
fn sum(v: &[i32]) -> i32 {
    v.iter().sum()
}
fn main() {
    let all = [
        Fault::Under { pc: 3, op: '+' },
        Fault::Zero(9),
        Fault::Limit,
        Fault::Off,
    ];
    for x in &all {
        println!("[{x:>12}] [{:<8}] [{:^9}] {}", x, x, x.shout());
    }
    println!("[{:>12}]", Fault::Limit);
    println!("{} {} {}", A(4).tag(), B::X.tag(), B::Y { n: 2 }.tag());
    let n = 5;
    println!(
        "{} {}",
        sum(std::slice::from_ref(&n)),
        sum(std::array::from_ref(&n))
    );
    let ts: Vec<Box<dyn Named>> = vec![Box::new(A(1)), Box::new(B::X)];
    println!("{}", ts.iter().map(|t| t.tag()).collect::<String>());
}
