use std::collections::LinkedList;
fn main() {
    let mut l: LinkedList<i32> = LinkedList::new();
    l.push_back(1);
    l.push_back(2);
    l.push_front(0);
    let mut m: LinkedList<i32> = [7, 8].into_iter().collect();
    l.append(&mut m);
    println!(
        "{:?} {} {:?} {:?} {}",
        l,
        l.len(),
        l.front(),
        l.back(),
        m.is_empty()
    );
    for x in l.iter_mut() {
        *x *= 2;
    }
    println!(
        "{:?} {}",
        l.iter().rev().collect::<Vec<_>>(),
        l.contains(&4)
    );
    while let Some(x) = l.pop_front() {
        print!("{x} ");
    }
    println!();
}
