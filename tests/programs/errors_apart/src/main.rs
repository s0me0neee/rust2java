mod errors;
mod work;
use errors::AppError;
fn describe(e: &AppError) -> &'static str { if *e == AppError::Empty { "nothing" } else { "other" } }
fn main() {
    for v in [vec![1, 2], vec![], vec![3, -4]] {
        match work::twice(&v) {
            Ok(n) => println!("ok {n}"),
            Err(e) => println!("failed: {e} {}", describe(&e)),
        }
    }
    if let Err(e) = work::check(&[-1]) { println!("{e}"); }
}
