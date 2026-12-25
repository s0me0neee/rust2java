fn main() {
    fn each(v: &mut Vec<i32>, f: impl Fn(&mut i32)) {
        for x in v.iter_mut() {
            f(x);
        }
    }
    let mut v = vec![1, 2];
    each(&mut v, |x| *x += 1);
    println!("{v:?}");
    let g = |n: &mut i32, s: &mut String| {
        *n *= 2;
        s.push('.');
        *n
    };
    struct S {
        n: i32,
        s: String,
    }
    let mut s = S {
        n: 3,
        s: String::new(),
    };
    let r = g(&mut s.n, &mut s.s);
    println!("{r} {} {}", s.n, s.s);
}
