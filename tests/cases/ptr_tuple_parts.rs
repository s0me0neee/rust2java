fn main() {
    let mut s = (1, String::from("a"), vec![1]);
    {
        let (a, b, c) = &mut s;
        *a += 1;
        b.push('z');
        c.push(2);
    }
    println!("{s:?}");
    let t = &mut s;
    t.0 = 9;
    t.1.push_str("!");
    println!("{s:?}");
}
