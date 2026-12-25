// A generic d-ary heap with a comparator, plus event scheduling and k-way merge on top.
use std::cmp::Ordering;
use std::fmt::Debug;

struct Heap<T, F, const D: usize = 2>
where
    F: Fn(&T, &T) -> Ordering,
{
    items: Vec<T>,
    cmp: F,
}

impl<T, F: Fn(&T, &T) -> Ordering, const D: usize> Heap<T, F, D> {
    fn new(cmp: F) -> Self {
        Heap { items: Vec::new(), cmp }
    }

    fn from_vec(items: Vec<T>, cmp: F) -> Self {
        let mut heap = Heap { items, cmp };
        for i in (0..heap.items.len() / D + 1).rev() {
            heap.sift_down(i);
        }
        heap
    }

    fn less(&self, a: usize, b: usize) -> bool {
        (self.cmp)(&self.items[a], &self.items[b]) == Ordering::Less
    }

    fn sift_up(&mut self, mut i: usize) {
        while i > 0 {
            let parent = (i - 1) / D;
            if !self.less(i, parent) {
                break;
            }
            self.items.swap(i, parent);
            i = parent;
        }
    }

    fn sift_down(&mut self, mut i: usize) {
        loop {
            let first = i * D + 1;
            let Some(best) = (first..(first + D).min(self.items.len())).reduce(|a, b| if self.less(b, a) { b } else { a }) else {
                return;
            };
            if !self.less(best, i) {
                return;
            }
            self.items.swap(i, best);
            i = best;
        }
    }

    fn push(&mut self, item: T) {
        self.items.push(item);
        self.sift_up(self.items.len() - 1);
    }

    fn pop(&mut self) -> Option<T> {
        if self.items.is_empty() {
            return None;
        }
        let top = self.items.swap_remove(0);
        self.sift_down(0);
        Some(top)
    }

    fn peek(&self) -> Option<&T> {
        self.items.first()
    }

    fn len(&self) -> usize {
        self.items.len()
    }

    fn into_sorted(mut self) -> Vec<T> {
        std::iter::from_fn(|| self.pop()).collect()
    }
}

#[derive(Debug, Clone, PartialEq)]
struct Task {
    due: f32,
    priority: u8,
    name: &'static str,
}

fn merge<T: Ord + Clone + Debug>(lists: &[Vec<T>]) -> Vec<T> {
    let mut heads: Heap<(T, usize, usize), _> = Heap::new(|a: &(T, usize, usize), b: &(T, usize, usize)| a.cmp(b));
    for (i, list) in lists.iter().enumerate() {
        if let Some(first) = list.first() {
            heads.push((first.clone(), i, 0));
        }
    }
    let mut out = Vec::with_capacity(lists.iter().map(Vec::len).sum());
    while let Some((value, list, at)) = heads.pop() {
        out.push(value);
        if let Some(next) = lists[list].get(at + 1) {
            heads.push((next.clone(), list, at + 1));
        }
    }
    out
}

fn main() {
    let heap: Heap<i32, _, 4> = Heap::from_vec(vec![5, 3, 8, 1, 9, 2, 7, 3], |a: &i32, b: &i32| a.cmp(b));
    println!("{:?} {}", heap.peek(), heap.len());
    println!("{:?}", heap.into_sorted());

    let mut tasks: Heap<Task, _> = Heap::new(|a: &Task, b: &Task| a.due.partial_cmp(&b.due).unwrap().then_with(|| b.priority.cmp(&a.priority)));
    tasks.push(Task { due: 2.5, priority: 1, name: "report" });
    tasks.push(Task { due: 1.0, priority: 1, name: "standup" });
    tasks.push(Task { due: 1.0, priority: 9, name: "pager" });
    tasks.push(Task { due: 0.5, priority: 3, name: "coffee" });
    while let Some(Task { due, name, .. }) = tasks.pop() {
        println!("{due:>4.1} {name}");
        if name == "standup" {
            tasks.push(Task { due: due + 0.25, priority: 2, name: "follow-up" });
        }
    }
    println!("{:?}", merge(&[vec![1, 4, 9], vec![], vec![2, 4, 6, 8], vec![0]]));
    println!("{:?}", merge(&[vec!["b".to_string(), "d".to_string()], vec!["a".to_string(), "c".to_string()]]));
    let words = ["pear", "fig", "banana", "kiwi"];
    let by_len: Heap<&str, _, 3> = Heap::from_vec(words.to_vec(), |a: &&str, b: &&str| b.len().cmp(&a.len()).then(a.cmp(b)));
    println!("{:?}", by_len.into_sorted());
}
