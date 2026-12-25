fn main() {
    let mut a = 1;
    let r = &mut a;
    let rr = &mut *r;
    *rr += 1;
    *r += 1;
    let q = &mut r.clone();
    *q += 100;
    println!("{a}");
}
