use std::collections::BTreeMap;

#[derive(Debug, Default, Clone)]
struct Trie {
    children: BTreeMap<char, Trie>,
    count: usize,
}

impl Trie {
    fn insert(&mut self, word: &str) -> &mut Self {
        let mut node = &mut *self;
        for c in word.chars() {
            node = node.children.entry(c).or_default();
        }
        node.count += 1;
        self
    }

    fn node(&self, prefix: &str) -> Option<&Trie> {
        prefix.chars().try_fold(self, |node, c| node.children.get(&c))
    }

    fn contains(&self, word: &str) -> bool {
        self.node(word).is_some_and(|n| n.count > 0)
    }

    fn total(&self) -> usize {
        self.count + self.children.values().map(Trie::total).sum::<usize>()
    }

    fn walk<F: FnMut(&str, usize)>(&self, path: &mut String, visit: &mut F) {
        if self.count > 0 {
            visit(path, self.count);
        }
        for (c, child) in &self.children {
            path.push(*c);
            child.walk(path, visit);
            path.pop();
        }
    }

    fn complete(&self, prefix: &str, limit: usize) -> Vec<String> {
        let mut found: Vec<(usize, String)> = Vec::new();
        if let Some(node) = self.node(prefix) {
            node.walk(&mut prefix.to_string(), &mut |word, n| found.push((n, word.to_string())));
        }
        found.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
        found.into_iter().map(|(_, w)| w).take(limit).collect()
    }

    fn remove(&mut self, word: &str) -> bool {
        fn go(node: &mut Trie, mut rest: std::str::Chars<'_>) -> bool {
            match rest.next() {
                None => {
                    let had = node.count > 0;
                    node.count = node.count.saturating_sub(1);
                    had
                }
                Some(c) => {
                    let Some(child) = node.children.get_mut(&c) else { return false };
                    let removed = go(child, rest);
                    if child.count == 0 && child.children.is_empty() {
                        node.children.remove(&c);
                    }
                    removed
                }
            }
        }
        go(self, word.chars())
    }

    fn longest_common_prefix(&self) -> String {
        let mut out = String::new();
        let mut node = self;
        while node.count == 0 && node.children.len() == 1 {
            let (c, child) = node.children.iter().next().unwrap();
            out.push(*c);
            node = child;
        }
        out
    }

    fn fuzzy(&self, word: &[char], edits: u8) -> Vec<String> {
        let mut out = vec![];
        self.fuzzy_from(word, edits, &mut String::new(), &mut out);
        out.sort();
        out.dedup();
        out
    }

    fn fuzzy_from(&self, word: &[char], edits: u8, path: &mut String, out: &mut Vec<String>) {
        if word.len() <= edits as usize && self.count > 0 {
            out.push(path.clone());
        }
        for (&c, child) in &self.children {
            path.push(c);
            if let Some((&first, rest)) = word.split_first() {
                if first == c {
                    child.fuzzy_from(rest, edits, path, out);
                } else if edits > 0 {
                    child.fuzzy_from(rest, edits - 1, path, out);
                }
            }
            if edits > 0 {
                child.fuzzy_from(word, edits - 1, path, out);
            }
            path.pop();
        }
        if edits > 0 && !word.is_empty() {
            self.fuzzy_from(&word[1..], edits - 1, path, out);
        }
    }
}

impl<'a> FromIterator<&'a str> for Trie {
    fn from_iter<I: IntoIterator<Item = &'a str>>(iter: I) -> Self {
        let mut t = Trie::default();
        for w in iter {
            t.insert(w);
        }
        t
    }
}

fn main() {
    let text = "the then there these three the them tree trie try the then";
    let mut trie: Trie = text.split(' ').collect();
    println!("{} words, {:?}", trie.total(), trie.complete("the", 3));
    println!("{:?}", trie.complete("tr", 10));
    println!("{:?}", trie.complete("x", 10));
    println!("{} {} {}", trie.contains("them"), trie.contains("th"), trie.contains("zebra"));
    let mut longest = String::new();
    trie.walk(&mut String::new(), &mut |w, _| {
        if w.len() > longest.len() {
            longest = w.to_owned();
        }
    });
    println!("longest {longest}");
    println!("{} {}", trie.remove("the"), trie.remove("thx"));
    println!("{} {}", trie.remove("trie"), trie.contains("trie"));
    println!("{:?} total {}", trie.complete("t", 4), trie.total());
    let mut few = Trie::default();
    few.insert("interstellar").insert("internet").insert("interval");
    println!("{:?}", few.longest_common_prefix());
    println!("{:?}", trie.fuzzy(&['t', 'h', 'e', 'e'], 1));
    println!("{:?}", few.node("inter").map(|n| n.children.keys().collect::<String>()));
}
