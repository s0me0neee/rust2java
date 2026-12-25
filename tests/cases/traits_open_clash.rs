trait Kind {
    fn kind(&self) -> &'static str;
    fn size(&self) -> usize {
        1
    }
}
impl Kind for i32 {
    fn kind(&self) -> &'static str {
        "i32"
    }
}
impl Kind for u32 {
    fn kind(&self) -> &'static str {
        "u32"
    }
}
fn main() {
    println!("{} {}", 5i32.kind(), 5u32.kind());
    println!("{}", 5u32.size());
}
