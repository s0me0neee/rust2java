fn main() {
    println!("{}", more().len());
    let ch = 'x';
    let a = format!("{:?}", ch);
    let b = format!("{}", ch);
    let n = 5u8;
    println!("{} {} {}", a.len(), b.len(), format!("{:?}", n).len());
    println!("{}", format!("{:?}", 'q').len() + format!("{ch:?}").len());
}
fn more() -> Vec<String> {
    let v = vec![1, 2];
    let o = Some(3);
    let s = "t";
    let big = vec![u64::MAX];
    vec![
        format!("{:?}", v),
        format!("{:?}", o.is_some()),
        format!("{:?}", s),
        format!("{:?}", big),
        format!("{:?}", 1.5),
    ]
}
