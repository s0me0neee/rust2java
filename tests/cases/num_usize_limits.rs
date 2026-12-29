struct Q {
    limit: Option<usize>,
    skip: Option<usize>,
}
fn page(q: &Q, v: &[i32]) -> Vec<i32> {
    let mut f = v.to_vec();
    f.truncate(q.limit.unwrap_or(usize::MAX));
    f
}
fn page2(q: &Q, v: &[i32]) -> Vec<i32> {
    v.iter()
        .skip(q.skip.unwrap_or(0))
        .take(q.limit.unwrap_or(usize::MAX))
        .cloned()
        .collect()
}
fn lim(n: usize, v: &[i32]) -> usize {
    let end = n.min(v.len());
    let s: i32 = v[..end].iter().sum();
    s as usize + end
}
fn pre(r: usize, v: &[i32]) -> Vec<i32> {
    let i = r.wrapping_sub(1);
    v.iter().take(i).cloned().collect()
}
fn cut(r: usize, s: &str) -> String {
    let i = r.wrapping_sub(1);
    s.chars().take(i).collect()
}
fn sk(r: usize, v: &[i32]) -> usize {
    let i = r.wrapping_sub(1);
    v.iter().skip(i).count()
}
fn nt(r: usize, v: &[i32]) -> Option<i32> {
    let i = r.wrapping_sub(1);
    v.iter().nth(i).copied()
}
fn tr(r: usize, v: &[i32]) -> Vec<i32> {
    let i = r.wrapping_sub(1);
    let mut w = v.to_vec();
    w.truncate(i);
    w
}
fn lo(r: usize, v: &[i32]) -> i32 {
    let i = r.wrapping_sub(1);
    let mut t = 0;
    for k in 0..v.len().min(i) {
        t += v[k];
    }
    t
}
fn sat(r: usize, v: &[i32]) -> usize {
    let i = r.wrapping_sub(1);
    v.len().saturating_sub(i)
}
fn mx(r: usize, c: usize) -> usize {
    let i = r.wrapping_sub(1);
    if i.max(c) >= 3 { 1 } else { 0 }
}
fn near(r: usize, v: &[i32]) -> usize {
    let mut n = 0;
    for i in r.wrapping_sub(1)..=r + 1 {
        if i < v.len() {
            n += 1;
        }
    }
    n
}
fn big(h: u64, v: &[i32]) -> usize {
    let n = h as usize;
    println!("{n}");
    v.iter().take(n).count()
}
fn main() {
    println!(
        "{} {} {}",
        near(0, &[1, 2]),
        near(1, &[1, 2]),
        big(u64::MAX, &[1, 2])
    );
    let v = [5, 6, 7, 8];
    let raw = "2".parse::<i64>().unwrap() as usize;
    for l in [None, Some(raw), Some(usize::MAX)] {
        let q = Q {
            limit: l,
            skip: Some(1),
        };
        println!("{:?} {:?}", page(&q, &v), page2(&q, &v));
    }
    println!(
        "{:?} {:?} {} {} {}",
        hints(0, &v),
        hints(2, &v),
        bound(0),
        bound(3),
        steps(50)
    );
    println!("{} {}", lim(usize::MAX, &v), lim(2, &v));
    for r in [0, 1, 3] {
        println!(
            "{:?} {:?} {} {:?} {:?} {} {} {}",
            pre(r, &v),
            cut(r, "abcd"),
            sk(r, &v),
            nt(r, &v),
            tr(r, &v),
            lo(r, &v),
            sat(r, &v),
            mx(r, 2)
        );
    }
}
fn hints(r: usize, v: &[i32]) -> (usize, Option<usize>) {
    let i = r.wrapping_sub(1);
    v.iter().skip(i).size_hint()
}
fn bound(r: usize) -> usize {
    let end = r.wrapping_sub(1);
    let mut n = 0;
    for k in 0..end {
        if k == 4 {
            break;
        }
        n += 1;
    }
    n
}
fn steps(n: usize) -> usize {
    let mut c = 0;
    for i in 0..usize::MAX {
        if i * i > n {
            break;
        }
        c += 1;
    }
    c
}
