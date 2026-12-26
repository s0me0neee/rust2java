use std::collections::BTreeMap;
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Sku(String);
impl From<&str> for Sku {
    fn from(s: &str) -> Self { Sku(s.to_uppercase()) }
}
fn main() {
    let lines = [("a", 1u32), ("b", 2), ("A", 5)];
    let mut m: BTreeMap<Sku, u32> = BTreeMap::new();
    for &(sku, n) in lines.iter() {
        *m.entry(sku.into()).or_insert(0) += n;
    }
    m.insert("z".into(), 9);
    let k: Sku = "b".into();
    println!("{m:?} {:?} {:?}", m.get(&k), m.contains_key(&"q".into()));
}
