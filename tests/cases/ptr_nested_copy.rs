#[derive(Debug, Clone, Copy, PartialEq)]
struct Grid {
    d: [[i32; 2]; 2],
}
#[derive(Debug, Clone)]
struct Rows {
    v: Vec<Vec<i32>>,
    o: Option<Vec<i32>>,
}
fn bump(mut g: Grid) -> Grid {
    g.d[0][0] += 1;
    g
}
fn main() {
    let a = Grid {
        d: [[1, 2], [3, 4]],
    };
    let mut b = a;
    b.d[0][0] = 9;
    println!("{:?} {:?}", a.d, b.d);
    let c = bump(a);
    println!("{:?} {:?}", a.d, c.d);
    let r = Rows {
        v: vec![vec![1], vec![2]],
        o: Some(vec![1]),
    };
    let mut s = r.clone();
    s.v[0].push(5);
    if let Some(o) = s.o.as_mut() {
        o.push(7);
    }
    println!("{:?} {:?} {:?} {:?}", r.v, s.v, r.o, s.o);
    let m = [[0; 3]; 2];
    let mut n = m;
    n[1][1] = 4;
    println!("{:?} {:?}", m, n);
    let v = vec![[1, 2], [3, 4]];
    let mut w = v.clone();
    w[0][0] = 100;
    println!("{:?} {:?}", v, w);
}
