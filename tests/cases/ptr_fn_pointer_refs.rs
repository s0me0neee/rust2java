fn main() {
    fn inc(n: &mut i32) {
        *n += 1;
    }
    fn app(f: fn(&mut i32), n: &mut i32) {
        f(n);
        f(n);
    }
    let mut x = 1;
    app(inc, &mut x);
    println!("{x}");
    let fs: [fn(&mut i32); 1] = [inc];
    fs[0](&mut x);
    println!("{x}");
}
