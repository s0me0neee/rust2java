use std::cmp::Ordering;
use std::fmt::{self, Debug, Display};

type Link<K, V> = Option<Box<Node<K, V>>>;

struct Node<K, V> {
    key: K,
    value: V,
    left: Link<K, V>,
    right: Link<K, V>,
}

struct TreeMap<K, V> {
    root: Link<K, V>,
    len: usize,
}

impl<K: Ord, V> TreeMap<K, V> {
    fn new() -> Self {
        TreeMap { root: None, len: 0 }
    }

    fn insert(&mut self, key: K, value: V) -> Option<V> {
        let mut link = &mut self.root;
        while let Some(node) = link {
            match key.cmp(&node.key) {
                Ordering::Less => link = &mut node.left,
                Ordering::Greater => link = &mut node.right,
                Ordering::Equal => return Some(std::mem::replace(&mut node.value, value)),
            }
        }
        *link = Some(Box::new(Node { key, value, left: None, right: None }));
        self.len += 1;
        None
    }

    fn get(&self, key: &K) -> Option<&V> {
        let mut link = self.root.as_ref();
        while let Some(node) = link {
            link = match key.cmp(&node.key) {
                Ordering::Less => node.left.as_ref(),
                Ordering::Greater => node.right.as_ref(),
                Ordering::Equal => return Some(&node.value),
            };
        }
        None
    }

    fn remove(&mut self, key: &K) -> Option<V> {
        fn take_min<K, V>(link: &mut Link<K, V>) -> Option<Box<Node<K, V>>> {
            if link.as_ref()?.left.is_some() {
                take_min(&mut link.as_mut().unwrap().left)
            } else {
                let mut node = link.take()?;
                *link = node.right.take();
                Some(node)
            }
        }
        fn go<K: Ord, V>(link: &mut Link<K, V>, key: &K) -> Option<V> {
            let node = link.as_mut()?;
            match key.cmp(&node.key) {
                Ordering::Less => go(&mut node.left, key),
                Ordering::Greater => go(&mut node.right, key),
                Ordering::Equal => {
                    let mut old = link.take()?;
                    *link = match (old.left.take(), old.right.take()) {
                        (None, None) => None,
                        (Some(l), None) => Some(l),
                        (None, Some(r)) => Some(r),
                        (Some(l), Some(r)) => {
                            let mut right = Some(r);
                            let mut min = take_min(&mut right).unwrap();
                            min.left = Some(l);
                            min.right = right;
                            Some(min)
                        }
                    };
                    Some(old.value)
                }
            }
        }
        let removed = go(&mut self.root, key);
        if removed.is_some() {
            self.len -= 1;
        }
        removed
    }

    fn height(&self) -> usize {
        fn go<K, V>(link: &Link<K, V>) -> usize {
            match link {
                None => 0,
                Some(n) => 1 + go(&n.left).max(go(&n.right)),
            }
        }
        go(&self.root)
    }

    fn iter(&self) -> InOrder<'_, K, V> {
        let mut it = InOrder { stack: Vec::new() };
        it.push_left(self.root.as_deref());
        it
    }

    fn for_each_mut(&mut self, mut f: impl FnMut(&K, &mut V)) {
        fn go<K, V>(link: &mut Link<K, V>, f: &mut dyn FnMut(&K, &mut V)) {
            if let Some(node) = link {
                go(&mut node.left, f);
                f(&node.key, &mut node.value);
                go(&mut node.right, f);
            }
        }
        go(&mut self.root, &mut f);
    }
}

struct InOrder<'a, K, V> {
    stack: Vec<&'a Node<K, V>>,
}

impl<'a, K, V> InOrder<'a, K, V> {
    fn push_left(&mut self, mut node: Option<&'a Node<K, V>>) {
        while let Some(n) = node {
            self.stack.push(n);
            node = n.left.as_deref();
        }
    }
}

impl<'a, K, V> Iterator for InOrder<'a, K, V> {
    type Item = (&'a K, &'a V);
    fn next(&mut self) -> Option<Self::Item> {
        let node = self.stack.pop()?;
        self.push_left(node.right.as_deref());
        Some((&node.key, &node.value))
    }
}

impl<K: Ord + Display, V: Debug> Display for TreeMap<K, V> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fn go<K: Display, V: Debug>(link: &Link<K, V>, depth: usize, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            if let Some(n) = link {
                go(&n.right, depth + 1, f)?;
                writeln!(f, "{:indent$}{}={:?}", "", n.key, n.value, indent = depth * 3)?;
                go(&n.left, depth + 1, f)?;
            }
            Ok(())
        }
        go(&self.root, 0, f)
    }
}

impl<K: Ord, V> FromIterator<(K, V)> for TreeMap<K, V> {
    fn from_iter<T: IntoIterator<Item = (K, V)>>(iter: T) -> Self {
        let mut map = TreeMap::new();
        iter.into_iter().for_each(|(k, v)| {
            map.insert(k, v);
        });
        map
    }
}

fn main() {
    let mut map: TreeMap<i32, String> = [50, 30, 70, 20, 40, 60, 80, 35, 45].iter().map(|&k| (k, format!("v{k}"))).collect();
    print!("{map}");
    println!("len {} height {}", map.len, map.height());
    println!("{:?} {:?}", map.insert(40, "forty".to_string()), map.get(&40));
    println!("{:?} {:?} {:?}", map.remove(&30), map.remove(&99), map.remove(&20));
    println!("{:?}", map.iter().map(|(k, _)| *k).collect::<Vec<_>>());
    println!("{:?}", map.remove(&50));
    map.for_each_mut(|k, v| {
        if k % 20 == 0 {
            v.push('!');
        }
    });
    print!("{map}");
    let sum: i32 = map.iter().map(|(k, _)| k).sum();
    println!("sum {sum} len {} height {}", map.len, map.height());
    for k in [70, 60, 80, 45, 40, 35] {
        map.remove(&k);
    }
    println!("empty {} {:?}", map.root.is_none(), map.iter().next());
    let words: TreeMap<&str, usize> = "to be or not to be".split(' ').enumerate().map(|(i, w)| (w, i)).collect();
    println!("{}", words.iter().map(|(w, i)| format!("{w}@{i}")).collect::<Vec<_>>().join(" "));
}
