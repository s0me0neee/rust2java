fn main() {
    fn pick<'a>(a: &'a mut i32, b: &'a mut i32, f: bool) -> &'a mut i32 {
        if f {
            a
        } else {
            b
        }
    }
    struct S {
        a: i32,
        b: i32,
    }
    let mut s = S { a: 1, b: 2 };
    *pick(&mut s.a, &mut s.b, false) += 5;
    let mut v = vec![1, 2];
    let (l, r) = v.split_at_mut(1);
    *pick(&mut l[0], &mut r[0], true) = 9;
    println!("{} {} {v:?}", s.a, s.b);
}
