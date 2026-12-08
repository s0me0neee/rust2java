// Range bounds are evaluated once, even when the loop changes what they read.
use std::io::stdin;

fn rest(v: &[i32], k: usize) {
    const N: usize = 3;
    let mut acc = vec![0; N];
    for i in 0..N {
        acc[i] += i;
    }
    for i in 0..v.len() - 1 {
        print!("{} ", v[i]);
    }
    for i in (0..k).rev() {
        print!("{i} ");
    }
    let mut w = vec![1, 2, 3];
    for i in 0..w.len() {
        w[i] *= 2;
    }
    let mut x = 10;
    for i in (0..x).step_by(3) {
        x -= 1;
        print!("{i} ");
    }
    println!("{:?} {:?} {x}", acc, w);
}

fn main() {
    let mut v = vec![1, 2];
    for i in 0..v.len() {
        v.push(v[i] * 10);
    }
    let mut ls = stdin().lines();
    let mut total = 0;
    for _ in 0..ls.next().unwrap().unwrap().trim().parse::<usize>().unwrap() {
        total += ls.next().unwrap().unwrap().trim().parse::<usize>().unwrap();
    }
    let mut n = 3;
    for _ in 0..n {
        n += 1;
    }
    let sizes = [2, 1];
    for _ in 0..sizes[0] {
        total += 100;
    }
    println!("{:?} {total} {n}", v);
    rest(&[5, 6, 7], 2);
}
