trait Day {
    type In;
    type Out: std::fmt::Debug;
    fn parse(s: &str) -> Self::In;
    fn part1(i: &Self::In) -> Self::Out;
    fn part2(&self, i: &Self::In) -> Option<Self::Out>;
}
struct D1;
struct D2 {
    k: usize,
}
impl Day for D1 {
    type In = Vec<i32>;
    type Out = i32;
    fn parse(s: &str) -> Vec<i32> {
        s.split(',').map(|x| x.parse().unwrap()).collect()
    }
    fn part1(i: &Vec<i32>) -> i32 {
        i.iter().sum()
    }
    fn part2(&self, i: &Vec<i32>) -> Option<i32> {
        i.iter().copied().max()
    }
}
impl Day for D2 {
    type In = String;
    type Out = String;
    fn parse(s: &str) -> String {
        s.to_uppercase()
    }
    fn part1(i: &String) -> String {
        i.repeat(2)
    }
    fn part2(&self, i: &String) -> Option<String> {
        i.get(..self.k).map(|s| s.to_string())
    }
}
fn go<D: Day>(d: &D, s: &str) -> Option<D::Out> {
    let i = D::parse(s);
    println!("{:?}", D::part1(&i));
    d.part2(&i)
}
fn main() {
    println!("{:?}", go(&D1, "4,9,2"));
    println!("{:?}", go(&D2 { k: 3 }, "abcd"));
}
