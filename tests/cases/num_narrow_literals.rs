use std::collections::{BTreeMap, HashMap, VecDeque};

#[derive(Debug, Clone, PartialEq, Default)]
struct Reply {
    status: u16,
    small: i8,
    body: String,
    codes: Vec<u16>,
    last: Option<i16>,
}
#[derive(Debug, Clone, Copy, PartialEq)]
struct Pair(u16, i16);
#[derive(Debug)]
enum Event {
    Code(u16),
    Move { dx: i8, dy: i8 },
}

impl Pair {
    fn unit() -> Self {
        Self(1, -1)
    }
}

fn reply(ok: bool) -> Reply {
    if ok {
        Reply { status: 200, small: -3, ..Default::default() }
    } else {
        Reply { status: 404, small: 2, body: "x".into(), codes: vec![1, 2], last: Some(-5) }
    }
}

fn checked(n: i32) -> Result<u16, i8> {
    if n > 0 { Ok(7) } else { Err(-1) }
}

fn main() {
    println!("{:?} {:?}", reply(true), reply(false));
    println!("{:?} {:?}", Pair(7, -8), Pair::unit());
    println!("{:?} {:?}", Event::Code(9), Event::Move { dx: 1, dy: -1 });
    println!("{:?} {:?}", checked(1), checked(-1));
    let some: Option<u16> = Some(5);
    println!("{:?} {}", some, some.unwrap_or(3) + some.map_or(1, |x| x * 2));
    let mut list: Vec<u16> = vec![3, 1, 2];
    list.push(65535);
    list.insert(0, 9);
    list.extend([4, 5]);
    list[1] = 8;
    println!("{list:?} {} {:?}", list.contains(&65535), list.iter().position(|&x| x == 8));
    let mut grid = [[0i8; 3]; 2];
    grid[1][2] = -4;
    println!("{grid:?} {:?}", [1i16, 2, 3]);
    let mut map: BTreeMap<u16, i8> = BTreeMap::new();
    map.insert(1, 2);
    *map.entry(1).or_insert(0) += 5;
    *map.entry(2).or_insert(9) -= 1;
    println!("{map:?} {:?} {}", map.get(&1), map.contains_key(&2));
    let ports: HashMap<&str, u16> = HashMap::from([("http", 80)]);
    println!("{} {:?}", ports["http"], ports.get("ftp").copied().unwrap_or(21));
    let mut q: VecDeque<i16> = VecDeque::from([1, 2]);
    q.push_back(3);
    q.push_front(-1);
    println!("{q:?} {:?}", q.iter().max());
    let t: (u16, &str, i8) = (1, "a", 2);
    println!("{t:?} {}", t.0 + 1);
}
