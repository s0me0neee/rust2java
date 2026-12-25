fn main() {
    struct N {
        v: i32,
        next: Option<Box<N>>,
    }
    fn take(o: &mut Option<i32>) -> Option<i32> {
        o.take()
    }
    let mut s = (Some(1), 2);
    println!("{:?} {:?}", take(&mut s.0), s.1);
    println!("{s:?}");
    let mut n = N {
        v: 1,
        next: Some(Box::new(N { v: 2, next: None })),
    };
    if let Some(x) = n.next.as_mut() {
        x.v = 5;
        x.next = Some(Box::new(N { v: 6, next: None }));
    }
    let mut c = Some(&mut n);
    while let Some(x) = c {
        x.v += 1;
        print!("{} ", x.v);
        c = x.next.as_deref_mut();
    }
    println!("{}", n.v);
    let o = std::mem::replace(&mut n.next, None);
    println!("{} {}", o.is_some(), n.next.is_none());
}
