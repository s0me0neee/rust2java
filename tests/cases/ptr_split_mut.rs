fn main() {
    let mut v = vec![1, 2, 3, 4];
    for c in v.chunks_mut(2) {
        c.swap(0, 1);
        c[0] += 10;
    }
    println!("{v:?}");
    let (l, r) = v.split_at_mut(2);
    l[0] = r[1];
    std::mem::swap(&mut l[1], &mut r[0]);
    println!("{v:?}");
}
