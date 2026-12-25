fn check(n: i32) -> Option<()> { if n > 0 { Some(()) } else { None } }
fn both(a: i32, b: i32) -> Option<()> { check(a)?; check(b)?; Some(()) }
fn main() {
    println!("{:?} {:?}", check(1), check(-1)); println!("{}", both(1, 2).is_some()); println!("{}", both(1, 0).is_none());
    if check(3).is_some() { println!("ok"); } if let Some(()) = check(3) { println!("unit"); }
    match both(2, 2) { Some(()) => println!("both"), None => println!("none") } match both(2, -2) { Some(_) => println!("both"), None => println!("none") }
    let r: Result<(), String> = check(0).ok_or("bad".to_string()); println!("{r:?}");
    println!("{:?}", check(5).map(|_| 7)); Some(4).map(|n| println!("got {n}"));
    println!("{}", check(1) == Some(()));
}
