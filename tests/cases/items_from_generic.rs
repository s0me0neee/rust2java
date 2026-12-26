#[derive(Debug)]
struct Data { n: usize, text: String }
impl<T: std::fmt::Debug> From<Vec<T>> for Data {
    fn from(v: Vec<T>) -> Self { Data { n: v.len(), text: format!("{:?}", v.first()) } }
}
fn main() {
    println!("{:?} {:?}", Data::from(vec![1, 2]), Data::from(vec!["a"]));
    let d: Data = vec!['x'].into();
    println!("{d:?}");
}
