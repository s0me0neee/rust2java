#[derive(Debug, Clone)]
struct W(i32);
#[derive(Debug, Clone)]
struct G<T>(T, i32);
#[derive(Debug, Clone)]
struct C<const N: usize>(i32);
#[derive(Debug, Clone)]
struct U;
impl W {
    fn new(x: i32) -> Self {
        Self(x)
    }
    fn all() -> Vec<Self> {
        (0..2).map(Self).collect()
    }
}
impl<T> G<T> {
    fn new(t: T) -> Self {
        Self(t, 1)
    }
}
impl<const N: usize> C<N> {
    fn new(x: i32) -> Self {
        Self(x)
    }
}
impl U {
    fn new() -> Self {
        Self
    }
}
impl From<i32> for W {
    fn from(x: i32) -> Self {
        Self(x + 1)
    }
}
fn main() {
    println!(
        "{:?} {:?} {:?} {:?} {:?} {:?}",
        W::new(1),
        G::new("a"),
        C::<3>::new(2),
        U::new(),
        W::all(),
        W::from(4)
    );
}
