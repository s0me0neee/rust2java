fn n(x: i32) -> i32 {
    print!("{x} ");
    x
}

fn main() {
    println!("{:?}", Some(n(1)).unwrap_or(n(2)));
    println!("{:?}", None.unwrap_or(n(2)));
    println!("{:?}", Some(n(1)).or(Some(n(2))));
    println!("{:?}", Some(n(1)).and(Some(n(2))));
    println!("{:?}", Some(n(1)).xor(Some(n(2))));
    println!("{:?}", Some(n(1)).zip(Some(n(2))));
    println!("{:?}", Some(n(1)).filter(|x| *x > n(0)));
    println!("{:?}", Some(n(1)).map_or(n(5), |x| x + n(2)));
    println!("{:?}", None::<i32>.map_or(n(5), |x| x + n(2)));
    println!("{:?}", Some(n(1)).map_or_else(|| n(5), |x| x + n(2)));
    println!("{:?}", Some(n(1)).ok_or(n(2)));
    println!("{:?}", None::<i32>.ok_or(n(2)));
    println!("{:?}", Some(n(1)).is_some_and(|x| x > n(0)));
    println!("{:?}", Some(n(1)).unwrap_or_else(|| n(9)));
    println!("{:?}", Some(n(1)).and_then(|x| Some(x + n(4))));
    println!("{:?}", Ok::<i32, i32>(n(1)).unwrap_or(n(2)));
    println!("{:?}", Err::<i32, i32>(n(1)).unwrap_or(n(2)));
    println!("{:?}", Ok::<i32, i32>(n(1)).map(|x| x * n(3)));
    println!("{:?}", Err::<i32, i32>(n(1)).map_err(|x| x * n(3)));
    println!("{:?}", Ok::<i32, i32>(n(1)).and(Ok::<i32, i32>(n(2))));
    println!("{:?}", Err::<i32, i32>(n(1)).or(Ok::<i32, i32>(n(2))));
    println!("{:?}", Ok::<i32, i32>(n(1)).map_or(n(2), |x| x + n(3)));
    println!("{:?}", (n(1) > n(0)).then_some(n(4)));
    println!("{:?}", (n(1) > n(2)).then(|| n(4)));
    println!("{:?}", Some(n(3)) == Some(n(3)));
    println!("{:?}", if n(1) > n(2) { n(3) } else { n(4) });
    println!("{:?}", match n(2) { 1 => n(5), x if x == n(2) => n(6), _ => n(7) });
}
