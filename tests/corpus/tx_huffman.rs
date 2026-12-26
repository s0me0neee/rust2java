use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap, HashMap};

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Node {
    Leaf { symbol: char },
    Inner { left: Box<Node>, right: Box<Node> },
}

#[derive(Default)]
struct BitWriter {
    bytes: Vec<u8>,
    used: u8,
}

impl BitWriter {
    fn push(&mut self, bit: bool) {
        if self.used == 0 {
            self.bytes.push(0);
        }
        if bit {
            let last = self.bytes.len() - 1;
            self.bytes[last] |= 1 << (7 - self.used);
        }
        self.used = (self.used + 1) % 8;
    }

    fn len(&self) -> usize {
        match self.used {
            0 => self.bytes.len() * 8,
            u => (self.bytes.len() - 1) * 8 + u as usize,
        }
    }
}

fn frequencies(text: &str) -> BTreeMap<char, usize> {
    text.chars().fold(BTreeMap::new(), |mut m, c| {
        *m.entry(c).or_insert(0) += 1;
        m
    })
}

fn build_tree(freq: &BTreeMap<char, usize>) -> Option<Node> {
    let mut heap: BinaryHeap<Reverse<(usize, usize, Node)>> = freq
        .iter()
        .enumerate()
        .map(|(order, (&symbol, &count))| Reverse((count, order, Node::Leaf { symbol })))
        .collect();
    let mut order = heap.len();
    while heap.len() > 1 {
        let Reverse((c1, _, left)) = heap.pop()?;
        let Reverse((c2, _, right)) = heap.pop()?;
        heap.push(Reverse((c1 + c2, order, Node::Inner { left: Box::new(left), right: Box::new(right) })));
        order += 1;
    }
    heap.pop().map(|Reverse((_, _, node))| node)
}

fn assign_codes(node: &Node, prefix: &mut Vec<bool>, codes: &mut HashMap<char, Vec<bool>>) {
    match node {
        Node::Leaf { symbol } => {
            let code = if prefix.is_empty() { vec![false] } else { prefix.clone() };
            codes.insert(*symbol, code);
        }
        Node::Inner { left, right } => {
            prefix.push(false);
            assign_codes(left, prefix, codes);
            prefix.pop();
            prefix.push(true);
            assign_codes(right, prefix, codes);
            prefix.pop();
        }
    }
}

fn encode(text: &str, codes: &HashMap<char, Vec<bool>>) -> BitWriter {
    let mut w = BitWriter::default();
    for c in text.chars() {
        for &bit in &codes[&c] {
            w.push(bit);
        }
    }
    w
}

fn decode(tree: &Node, bits: &BitWriter) -> String {
    let mut out = String::new();
    let mut node = tree;
    for i in 0..bits.len() {
        let bit = bits.bytes[i / 8] >> (7 - i % 8) & 1;
        if let Node::Inner { left, right } = node {
            node = if bit == 0 { left } else { right };
        }
        if let Node::Leaf { symbol } = node {
            out.push(*symbol);
            node = tree;
        }
    }
    out
}

fn main() {
    for text in ["abracadabra alakazam", "aaaa", "she sells sea shells"] {
        let freq = frequencies(text);
        let tree = build_tree(&freq).expect("some text");
        let mut codes = HashMap::new();
        assign_codes(&tree, &mut Vec::new(), &mut codes);
        let mut table: Vec<(&char, String)> = codes
            .iter()
            .map(|(c, bits)| (c, bits.iter().map(|&b| if b { '1' } else { '0' }).collect()))
            .collect();
        table.sort_by(|a, b| a.1.len().cmp(&b.1.len()).then(a.0.cmp(b.0)));
        for (c, code) in &table {
            print!("{c:?}={code} ");
        }
        println!();
        let packed = encode(text, &codes);
        let hex: Vec<String> = packed.bytes.iter().map(|b| format!("{b:02x}")).collect();
        println!("{} bits, {} bytes: {}", packed.len(), packed.bytes.len(), hex.join(" "));
        let ratio = packed.len() as f64 / (text.len() * 8) as f64;
        println!("ratio {:.1}%, ok: {}", ratio * 100.0, decode(&tree, &packed) == text);
    }
    println!("{:?}", build_tree(&BTreeMap::new()));
}
