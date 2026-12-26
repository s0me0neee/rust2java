#[derive(Debug)]
enum Side { White, Black }
fn side(s: &str) -> Result<Side, String> {
    let (_, turn) = s.split_once(' ').ok_or("none")?;
    let turn = match turn {
        "w" => Side::White,
        "b" => Side::Black,
        t => return Err(format!("bad {t}")),
    };
    Ok(turn)
}
fn plain(s: &str) -> i32 {
    let turn = s.trim();
    let turn = match turn {
        "w" => 1,
        t => return t.len() as i32,
    };
    turn
}
fn main() {
    println!("{:?} {:?} {:?} {} {}", side("x w"), side("x q"), side("b"), plain("w "), plain("abc"));
}
