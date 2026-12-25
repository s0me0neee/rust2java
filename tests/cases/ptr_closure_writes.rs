struct S { n: i32, name: String, v: Vec<i32>, o: Option<i32> }
fn bump(n: &mut i32) -> i32 { *n += 1; *n }
fn add(s: &mut String, t: &str) { s.push_str(t); }
fn each(v: &[i32], mut f: impl FnMut(i32)) { for x in v { f(*x); } }
fn with<T>(s: &mut S, f: impl FnOnce(&mut S) -> T) -> T { f(s) }
fn main() {
    let mut s = S { n: 0, name: String::new(), v: vec![1, 2, 3], o: None };
    let list = vec![4, 5]; each(&list, |x| { bump(&mut s.n); add(&mut s.name, &x.to_string()); }); println!("{} {}", s.n, s.name);
    each(&list, |x| s.n += x + bump(&mut s.v[0])); println!("{} {:?}", s.n, s.v);
    let r = with(&mut s, |s| { let p = &mut s.n; *p += 5; bump(p) + bump(&mut s.n) }); println!("{r} {}", s.n);
    let t = with(&mut s, |s| bump(&mut s.n)); println!("{t}");
    let total: i32 = (0..3).map(|i| bump(&mut s.v[i])).sum(); println!("{total} {:?}", s.v);
    for i in 0..s.v.len() { let x = &mut s.v[i]; if *x % 2 == 0 { *x *= 10; } else { bump(x); } } println!("{:?}", s.v);
    let mut count = 0; let mut inc = |k: i32| { count += k; count }; inc(2); inc(3); println!("{count}");
    s.o = Some(1); let mut upd = || if let Some(n) = &mut s.o { *n += 1; }; upd(); upd(); println!("{:?}", s.o);
    let mut best = &mut s.v[0]; *best = 1; best = &mut s.n; *best = 2; println!("{} {:?}", s.n, s.v);
    let mut grid = vec![vec![0; 3]; 2]; for (r, row) in grid.iter_mut().enumerate() { for (c, cell) in row.iter_mut().enumerate() { *cell = r * 10 + c; } } let cell = &mut grid[1][2]; *cell += 1; println!("{grid:?}");
}
