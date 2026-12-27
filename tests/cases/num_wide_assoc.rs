trait Day {
    type In;
    type Out: std::fmt::Debug;
    fn parse(&self, s: &str) -> Self::In;
    fn part1(&self, i: &Self::In) -> Self::Out;
    fn part2(&self, i: &Self::In) -> Option<Self::Out>;
    fn name(&self) -> &'static str {
        "day"
    }
}
struct D1;
struct D2 {
    k: usize,
}
impl Day for D1 {
    type In = Vec<usize>;
    type Out = usize;
    fn parse(&self, s: &str) -> Vec<usize> {
        s.split(',').map(|x| x.parse().unwrap()).collect()
    }
    fn part1(&self, i: &Vec<usize>) -> usize {
        i.iter().map(|x| x * x).sum()
    }
    fn part2(&self, i: &Vec<usize>) -> Option<usize> {
        i.iter().map(|x| x * 70_000).max()
    }
}
impl Day for D2 {
    type In = String;
    type Out = String;
    fn parse(&self, s: &str) -> String {
        s.to_uppercase()
    }
    fn part1(&self, i: &String) -> String {
        i.repeat(2)
    }
    fn part2(&self, i: &String) -> Option<String> {
        i.get(..self.k).map(|s| s.to_string())
    }
    fn name(&self) -> &'static str {
        "two"
    }
}
fn go<D: Day>(d: &D, s: &str) -> (D::Out, Option<D::Out>) {
    let i = d.parse(s);
    let a = d.part1(&i);
    println!("{}: {:?}", d.name(), a);
    (a, d.part2(&i))
}
trait Conv<T> {
    fn conv(&self, t: T) -> T;
}
struct Times(usize);
impl Conv<usize> for Times {
    fn conv(&self, t: usize) -> usize {
        t * self.0
    }
}
struct Rep(usize);
impl Conv<String> for Rep {
    fn conv(&self, t: String) -> String {
        t.repeat(self.0)
    }
}
trait Plug {
    type Item;
    fn get(&self, i: usize) -> Option<Self::Item>;
    fn len(&self) -> usize;
    fn all(&self) -> Vec<Self::Item> {
        (0..self.len()).filter_map(|i| self.get(i)).collect()
    }
}
struct Sq(usize);
impl Plug for Sq {
    type Item = usize;
    fn get(&self, i: usize) -> Option<usize> {
        if i < self.0 {
            Some(i * i * 1_000_000_000)
        } else {
            None
        }
    }
    fn len(&self) -> usize {
        self.0
    }
}
fn last<P: Plug>(p: &P) -> Option<P::Item> {
    p.get(p.len() - 1)
}
fn main() {
    let (a, b) = go(&D1, "100000,3");
    println!("{} {:?}", a, b);
    println!("{:?}", go(&D2 { k: 3 }, "abcd"));
    println!(
        "{} {}",
        Times(3).conv(5usize),
        Rep(2).conv("ab".to_string())
    );
    println!("{:?} {:?}", Sq(4).all(), last(&Sq(4)).map(|x| x + 1));
}
