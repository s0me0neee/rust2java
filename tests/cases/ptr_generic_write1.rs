fn set<T>(x: &mut T, v: T) { *x = v; }
fn main() { let mut a = 1; set(&mut a, 5); println!("{a}"); let mut s = String::from("a"); set(&mut s, "b".to_string()); println!("{s}"); }
