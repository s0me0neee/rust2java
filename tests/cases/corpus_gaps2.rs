// Shapes found by the app_* corpus batch: Cow as its value, PhantomData, values_mut streams,
// Result sums, functions passed to flat_map/map, IntoIterator for &T, char::from_u32 surrogates.
use std::borrow::Cow;
use std::collections::HashMap;
use std::marker::PhantomData;

trait Area {
    fn area(&self) -> f64;
}

struct Sq(f64);

impl Area for Sq {
    fn area(&self) -> f64 {
        self.0 * self.0
    }
}

struct Tagged<T> {
    value: i32,
    tag: PhantomData<T>,
}

struct Bag {
    items: Vec<i32>,
}

struct BagIter<'a> {
    bag: &'a Bag,
    pos: usize,
}

impl<'a> Iterator for BagIter<'a> {
    type Item = &'a i32;
    fn next(&mut self) -> Option<&'a i32> {
        let v = self.bag.items.get(self.pos);
        self.pos += 1;
        v
    }
}

impl<'a> IntoIterator for &'a Bag {
    type Item = &'a i32;
    type IntoIter = BagIter<'a>;
    fn into_iter(self) -> BagIter<'a> {
        BagIter { bag: self, pos: 0 }
    }
}

fn shout(s: &str) -> Cow<'_, str> {
    if s.ends_with('!') { Cow::Borrowed(s) } else { Cow::Owned(format!("{}!", s)) }
}

fn digits(n: u32) -> Vec<u32> {
    n.to_string().chars().filter_map(|c| c.to_digit(10)).collect()
}

fn total(s: &str) -> Result<i64, std::num::ParseIntError> {
    s.split(',').map(|p| p.trim().parse::<i64>()).sum()
}

fn main() {
    let words: Vec<Cow<str>> = ["hi", "hey!"].iter().map(|w| shout(w)).collect();
    println!("{} {}", words.join(" "), shout("yo").into_owned().len());

    let t: Tagged<String> = Tagged { value: 7, tag: PhantomData };
    println!("{}", t.value);

    let mut groups: HashMap<&str, Vec<i32>> = HashMap::new();
    groups.insert("a", vec![1, 2]);
    groups.insert("b", vec![3]);
    groups.values_mut().for_each(|v| v.push(0));
    let mut sizes: Vec<usize> = groups.values().map(Vec::len).collect();
    sizes.sort();
    println!("{:?}", sizes);

    println!("{:?} {:?}", total("1, 2, 3"), total("4, x").is_err());
    println!("{:?}", [12u32, 305].iter().flat_map(|&n| digits(n)).collect::<Vec<_>>());
    println!("{:?}", [7u32, 40].into_iter().flat_map(digits).collect::<Vec<_>>());
    let sum: f64 = [Sq(1.0), Sq(2.0)].iter().map(Area::area).sum();
    println!("{}", sum);

    let bag = Bag { items: vec![4, 5, 6] };
    let mut acc = 0;
    for v in &bag {
        acc += v;
    }
    println!("{}", acc);
    println!("{:?} {:?} {:?}", char::from_u32(0x41), char::from_u32(0xD800), char::from_u32(0x110000));
}
