fn main() {
    struct N {
        v: i32,
        next: Option<Box<N>>,
    }
    struct L {
        head: Option<Box<N>>,
    }
    impl L {
        fn push_back(&mut self, v: i32) {
            let mut cur = &mut self.head;
            while let Some(n) = cur {
                cur = &mut n.next;
            }
            *cur = Some(Box::new(N { v, next: None }));
        }
        fn remove(&mut self, v: i32) -> bool {
            let mut cur = &mut self.head;
            loop {
                match cur {
                    None => return false,
                    Some(n) if n.v == v => {
                        *cur = n.next.take();
                        return true;
                    }
                    Some(n) => cur = &mut n.next,
                }
            }
        }
        fn all(&self) -> Vec<i32> {
            let mut o = vec![];
            let mut c = &self.head;
            while let Some(n) = c {
                o.push(n.v);
                c = &n.next;
            }
            o
        }
        fn rev(&mut self) {
            let mut p = None;
            let mut c = self.head.take();
            while let Some(mut n) = c {
                c = n.next.take();
                n.next = p;
                p = Some(n);
            }
            self.head = p;
        }
    }
    let mut l = L { head: None };
    for i in 1..5 {
        l.push_back(i);
    }
    println!("{:?} {} {}", l.all(), l.remove(3), l.remove(9));
    println!("{:?}", l.all());
    l.rev();
    println!("{:?}", l.all());
}
