fn swap_if<T: PartialOrd>(a: &mut T, b: &mut T) { if *a > *b { std::mem::swap(a, b); } }
fn main() { let (mut a, mut b) = (5, 2); swap_if(&mut a, &mut b); println!("{a} {b}"); let mut v = vec![3, 1]; let (l, r) = v.split_at_mut(1); swap_if(&mut l[0], &mut r[0]); println!("{v:?}"); }
