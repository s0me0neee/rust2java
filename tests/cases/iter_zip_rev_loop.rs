fn main() {
    let a = [5u32, 6, 7];
    let mut q = vec![0u32; 3];
    let mut rem = 0;
    for (slot, &limb) in q.iter_mut().zip(&a).rev() {
        let cur = rem * 10 + limb;
        *slot = cur / 3;
        rem = cur % 3;
    }
    println!("{q:?} {rem}");
    for (i, x) in a.iter().enumerate().rev() {
        print!("{i}:{x} ");
    }
    println!();
    for (x, y) in a.iter().zip([1, 2].iter()).rev() {
        print!("{} ", x * y);
    }
    println!();
    for (i, c) in "héy".chars().enumerate().collect::<Vec<_>>().into_iter().rev() {
        print!("{i}{c} ");
    }
    println!();
    let mut words = vec![String::from("a"), String::from("b")];
    for (i, w) in words.iter_mut().enumerate().rev() {
        w.push_str(&i.to_string());
        if i == 1 {
            continue;
        }
        w.push('!');
    }
    println!("{words:?}");
}
