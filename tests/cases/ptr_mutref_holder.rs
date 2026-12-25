fn main() {
    struct H<'a> {
        n: &'a mut i32,
        s: &'a mut String,
    }
    fn mk<'a>(n: &'a mut i32, s: &'a mut String) -> H<'a> {
        H { n, s }
    }
    impl H<'_> {
        fn go(&mut self) {
            *self.n += 1;
            self.s.push('x');
        }
    }
    struct D {
        n: i32,
        s: String,
    }
    let mut d = D {
        n: 1,
        s: String::new(),
    };
    {
        let mut h = mk(&mut d.n, &mut d.s);
        h.go();
        h.go();
    }
    println!("{} {}", d.n, d.s);
}
