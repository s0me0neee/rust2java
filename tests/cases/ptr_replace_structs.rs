fn main() {
    #[derive(Debug, Clone)]
    struct P {
        x: i32,
    }
    let mut v = vec![P { x: 1 }, P { x: 2 }];
    for p in v.iter_mut() {
        *p = P { x: p.x * 10 };
    }
    v.iter_mut().for_each(|p| p.x += 1);
    if let Some(p) = v.iter_mut().find(|p| p.x == 21) {
        *p = P { x: 0 };
    }
    let q = &mut v[0];
    *q = P { x: 77 };
    let c = v[0].clone();
    v[0].x = 5;
    println!("{v:?} {c:?}");
    let o = &mut Some(P { x: 3 });
    if let Some(p) = o {
        p.x = 4;
        *p = P { x: p.x + 1 };
    }
    println!("{o:?}");
}
