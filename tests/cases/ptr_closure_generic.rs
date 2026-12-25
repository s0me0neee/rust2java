use std::collections::BTreeMap;

struct Table<K, V> {
    rows: BTreeMap<K, V>,
}

impl<K: Ord + Clone, V> Table<K, V> {
    fn update<F: FnOnce(&mut V)>(&mut self, key: &K, f: F) -> bool {
        match self.rows.get_mut(key) {
            Some(v) => {
                f(v);
                true
            }
            None => false,
        }
    }

    fn each(&mut self, mut f: impl FnMut(&K, &mut V)) {
        for (k, v) in self.rows.iter_mut() {
            f(k, v);
        }
    }
}

struct Pair<T> {
    a: T,
    b: T,
}

impl<T> Pair<T> {
    fn both(&mut self, f: &mut dyn FnMut(&mut T)) {
        self.one(true, f);
        self.one(false, f);
    }
    fn one(&mut self, first: bool, f: &mut dyn FnMut(&mut T)) {
        if first { f(&mut self.a) } else { f(&mut self.b) }
    }
}

fn twice<T>(x: &mut T, f: impl Fn(&mut T)) {
    f(x);
    f(x);
}

fn main() {
    let mut t = Table { rows: BTreeMap::from([("a", 1), ("b", 2)]) };
    println!("{} {}", t.update(&"a", |v| *v += 10), t.update(&"z", |v| *v = 0));
    t.each(|k, v| if *k == "b" { *v *= 7 });
    println!("{:?}", t.rows);
    let mut lists = Table { rows: BTreeMap::from([(1, vec![1])]) };
    lists.update(&1, |v| v.push(2));
    lists.each(|k, v| v.push(*k * 100));
    println!("{:?}", lists.rows);
    let mut p = Pair { a: String::from("x"), b: String::from("y") };
    p.both(&mut |s| s.push('!'));
    println!("{} {}", p.a, p.b);
    let mut n = 3;
    twice(&mut n, |x| *x *= *x);
    println!("{n}");
}
