struct B<T> {
    f: Box<dyn Fn(T) -> T>,
    n: u32,
}
impl<T: Clone + 'static> B<T> {
    fn of(f: impl Fn(T) -> T + 'static) -> Self {
        B {
            f: Box::new(f),
            n: 1,
        }
    }
    fn twice(mut self) -> Self {
        self.n = 2;
        self
    }
    fn run(&self, x: T) -> T {
        let mut x = x;
        for _ in 0..self.n {
            x = (self.f)(x);
        }
        x
    }
}
fn curry<A: Copy + 'static, B: Copy + 'static, C: 'static>(
    f: impl Fn(A, B) -> C + 'static + Copy,
) -> impl Fn(A) -> Box<dyn Fn(B) -> C> {
    move |a| Box::new(move |b| f(a, b))
}
fn apply<A, R>(a: A, f: impl FnOnce(A) -> R) -> R {
    f(a)
}
fn main() {
    println!("{}", B::of(|x: i32| x * 3).twice().run(2));
    println!("{}", curry(|a: i32, b: i32| a * 10 + b)(4)(2));
    println!(
        "{}",
        apply(vec![1, 2, 3], |v| v
            .iter()
            .map(|x| x * 2)
            .collect::<Vec<i32>>())
        .len()
    );
    println!("{}", apply("ab", |s| s.to_uppercase()).to_lowercase());
}
