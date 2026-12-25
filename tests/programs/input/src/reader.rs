use std::io;
pub fn next() -> String {
    let mut s = String::new();
    io::stdin().read_line(&mut s).unwrap();
    s.trim().to_string()
}
pub fn nargs() -> usize {
    std::env::args().skip(1).count()
}
