use std::cmp::Ordering;
use std::io::{self, Read};

#[derive(Debug, Clone, PartialEq, Eq)]
enum Packet {
    Int(u32),
    List(Vec<Packet>),
}

fn parse(s: &[u8], pos: &mut usize) -> Packet {
    if s[*pos] == b'[' {
        *pos += 1;
        let mut items = Vec::new();
        while s[*pos] != b']' {
            items.push(parse(s, pos));
            if s[*pos] == b',' {
                *pos += 1;
            }
        }
        *pos += 1;
        Packet::List(items)
    } else {
        let start = *pos;
        while s[*pos].is_ascii_digit() {
            *pos += 1;
        }
        Packet::Int(std::str::from_utf8(&s[start..*pos]).unwrap().parse().unwrap())
    }
}

impl Ord for Packet {
    fn cmp(&self, other: &Self) -> Ordering {
        match (self, other) {
            (Packet::Int(a), Packet::Int(b)) => a.cmp(b),
            (Packet::List(a), Packet::List(b)) => a.cmp(b),
            (Packet::Int(a), Packet::List(_)) => Packet::List(vec![Packet::Int(*a)]).cmp(other),
            (Packet::List(_), Packet::Int(b)) => self.cmp(&Packet::List(vec![Packet::Int(*b)])),
        }
    }
}

impl PartialOrd for Packet {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

fn main() {
    let mut input = String::new();
    io::stdin().read_to_string(&mut input).unwrap();
    let mut packets: Vec<Packet> = input
        .lines()
        .filter(|l| !l.is_empty())
        .map(|l| parse(l.as_bytes(), &mut 0))
        .collect();
    let part1: usize = packets
        .chunks(2)
        .enumerate()
        .filter(|(_, pair)| pair[0] < pair[1])
        .map(|(i, _)| i + 1)
        .sum();
    println!("part 1: {part1}");
    let dividers = [parse(b"[[2]]", &mut 0), parse(b"[[6]]", &mut 0)];
    packets.extend(dividers.iter().cloned());
    packets.sort();
    let key: usize = dividers
        .iter()
        .map(|d| packets.iter().position(|p| p == d).unwrap() + 1)
        .product();
    println!("part 2: {key}");
    println!("{:?}", packets.first());
}
