use std::time::Duration;
fn main() {
    let mut seed = 12345u32;
    for _ in 0..400 {
        let mut v: Vec<u8> = Vec::new();
        for _ in 0..6 {
            seed = seed.wrapping_mul(1103515245).wrapping_add(12345);
            let pick = [
                0x41, 0xC3, 0xA9, 0xE2, 0x82, 0xAC, 0xED, 0xA0, 0x80, 0xF0, 0x9F, 0x98, 0xF4, 0x90,
                0xC0, 0xE0, 0xFF, 0x8F,
            ];
            v.push(pick[(seed >> 16) as usize % pick.len()]);
        }
        let parts: Vec<String> = v
            .utf8_chunks()
            .map(|c| format!("{}{:?}", c.valid(), c.invalid()))
            .collect();
        println!("{} | {}", parts.join(" "), v.escape_ascii());
    }
    for s in [
        0.1,
        1.5,
        0.000000001,
        2.7182818284,
        0.9999999995,
        1e-10,
        123456.789012345,
        0.3,
        4.35,
    ] {
        println!(
            "{:?} {:?}",
            Duration::from_secs_f64(s),
            Duration::from_secs_f64(s).as_secs_f64()
        );
    }
}
