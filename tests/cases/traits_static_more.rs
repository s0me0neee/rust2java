trait Zero {
    fn zero() -> Self;
    fn label(n: usize) -> String {
        "z".repeat(n)
    }
}
#[derive(Debug, Clone, Copy, PartialEq)]
struct P {
    x: i32,
    y: i32,
}
impl Zero for P {
    fn zero() -> Self {
        P { x: 0, y: 0 }
    }
}
#[derive(Debug, Clone, Copy, PartialEq)]
struct M(i64);
impl Zero for M {
    fn zero() -> Self {
        M(0)
    }
    fn label(n: usize) -> String {
        format!("m{n}")
    }
}
impl std::ops::Add for M {
    type Output = M;
    fn add(self, o: M) -> M {
        M(self.0 + o.0)
    }
}
impl std::ops::Add for P {
    type Output = P;
    fn add(self, o: P) -> P {
        P {
            x: self.x + o.x,
            y: self.y + o.y,
        }
    }
}
fn total<T: Zero + std::ops::Add<Output = T> + Copy>(v: &[T]) -> T {
    let mut s = T::zero();
    for &x in v {
        s = s + x;
    }
    s
}
fn both<T: Zero>() -> (T, String) {
    (T::zero(), T::label(2))
}
struct Acc<T> {
    items: Vec<T>,
}
impl<T: Zero + Copy> Acc<T> {
    fn new() -> Self {
        Acc {
            items: vec![T::zero()],
        }
    }
    fn reset(&mut self) {
        self.items.clear();
        self.items.push(T::zero());
    }
}
fn wrap<T: Zero>() -> Vec<T> {
    vec![both::<T>().0]
}
fn main() {
    println!(
        "{:?} {:?}",
        total(&[M(1), M(2)]),
        total(&[P { x: 1, y: 2 }, P { x: 3, y: 4 }])
    );
    println!("{:?} {:?}", both::<M>(), both::<P>());
    let mut a: Acc<M> = Acc::new();
    a.items.push(M(4));
    println!("{}", a.items.len());
    a.reset();
    println!("{:?}", a.items);
    println!("{:?}", wrap::<P>());
}
