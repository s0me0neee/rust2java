fn main() {
    let mut g = vec![vec![1, 2], vec![3]];
    for r in g.iter_mut() {
        *r = r.iter().map(|x| x + 1).collect();
    }
    g[0] = vec![9];
    let l = g.last_mut().unwrap();
    *l = vec![0; 2];
    l.push(5);
    std::mem::swap(&mut g[0], &mut vec![1]);
    println!("{g:?}");
    let (a, b) = g.split_at_mut(1);
    a[0].append(&mut b[0]);
    println!("{g:?}");
    g.swap(0, 1);
    println!("{g:?}");
}
