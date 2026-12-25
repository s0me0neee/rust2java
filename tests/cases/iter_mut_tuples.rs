fn main() {
    let mut v = vec![Some(1), None, Some(3)];
    v.iter_mut().for_each(|o| {
        if let Some(x) = o {
            *x += 1
        }
    });
    println!("{v:?}");
    let mut w = vec![(1, 2), (3, 4)];
    w.iter_mut().for_each(|p| p.0 += 10);
    w.iter_mut().for_each(|(a, b)| *a += *b);
    println!("{w:?}");
    for (i, (a, _)) in w.iter_mut().enumerate() {
        *a = i as i32;
    }
    println!("{w:?}");
}
