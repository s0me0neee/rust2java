fn main() {
    struct C {
        n: i32,
        h: [i32; 3],
        m: Option<String>,
    }
    impl C {
        fn n(&mut self) -> &mut i32 {
            &mut self.n
        }
        fn go(&mut self) -> &mut Self {
            self.n += 1;
            self
        }
        fn h(&mut self, i: usize) -> &mut i32 {
            &mut self.h[i]
        }
        fn name(&mut self) -> &mut String {
            self.m.get_or_insert_with(|| "x".to_string())
        }
    }
    let mut c = C {
        n: 1,
        h: [0; 3],
        m: None,
    };
    c.go().go().h(1).clone_from(&7);
    *c.go().n() += 5;
    c.name().push_str("yz");
    let k = c.n();
    *k += 1;
    let v = *k;
    println!("{v} {} {:?} {:?}", c.n, c.h, c.m);
    *c.h(2) = c.n;
    std::mem::swap(&mut c.n, &mut c.h[0]);
    println!("{} {:?}", c.n, c.h);
}
