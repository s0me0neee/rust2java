trait Vecish: Copy {
    fn plus(self, o: Self) -> Self;
    fn scale(self, k: i32) -> Self;
    fn dot(&self, o: &Self) -> i32;
    fn twice(self) -> Self {
        self.plus(self)
    }
    fn same(&self, o: &Self) -> bool {
        self.dot(o) == self.dot(self)
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
struct V2 {
    x: i32,
    y: i32,
}
#[derive(Clone, Copy, Debug, PartialEq)]
struct V1(i32);
impl Vecish for V2 {
    fn plus(self, o: Self) -> Self {
        V2 {
            x: self.x + o.x,
            y: self.y + o.y,
        }
    }
    fn scale(self, k: i32) -> V2 {
        V2 {
            x: self.x * k,
            y: self.y * k,
        }
    }
    fn dot(&self, o: &V2) -> i32 {
        self.x * o.x + self.y * o.y
    }
}
impl Vecish for V1 {
    fn plus(self, o: V1) -> V1 {
        V1(self.0 + o.0)
    }
    fn scale(self, k: i32) -> Self {
        V1(self.0 * k)
    }
    fn dot(&self, o: &Self) -> i32 {
        self.0 * o.0
    }
    fn twice(self) -> Self {
        V1(self.0 * 2)
    }
}
fn sum<T: Vecish>(xs: &[T]) -> T {
    let mut s = xs[0];
    for x in &xs[1..] {
        s = s.plus(*x);
    }
    s
}
fn lin<T: Vecish>(a: T, b: T, k: i32) -> T {
    a.scale(k).plus(b).twice()
}
fn best<T: Vecish>(xs: &[T], w: &T) -> i32 {
    xs.iter().map(|x| x.dot(w)).max().unwrap()
}
fn main() {
    println!(
        "{:?} {:?}",
        sum(&[V2 { x: 1, y: 2 }, V2 { x: 3, y: 4 }]),
        sum(&[V1(5), V1(6)])
    );
    println!(
        "{:?} {:?}",
        lin(V2 { x: 1, y: 0 }, V2 { x: 0, y: 1 }, 3),
        lin(V1(1), V1(2), 3)
    );
    println!(
        "{} {}",
        best(&[V1(3), V1(9)], &V1(2)),
        V2 { x: 1, y: 1 }.same(&V2 { x: 1, y: 1 })
    );
    println!("{:?}", V2 { x: 1, y: 1 }.twice().plus(V2 { x: 1, y: 0 }));
}
