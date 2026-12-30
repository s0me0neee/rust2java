// `{:?}` and the `escape_*` methods over characters every Unicode version agrees on.
fn main() {
    let blocks = [
        0x0000..0x0300u32,
        0x0300..0x0370,
        0x0400..0x0483,
        0x2000..0x2065,
        0x3000..0x302a,
    ];
    for (i, block) in blocks.into_iter().enumerate() {
        for code in block {
            let c = char::from_u32(code).unwrap();
            let s = format!("x{c}");
            print!(
                "{:?} {:?} {} {} ",
                c,
                s,
                s.escape_debug(),
                s.escape_default()
            );
        }
        println!("| {i}");
    }
    for s in [
        "\u{200b}",
        "a\u{301}",
        "\u{a0}",
        "\u{feff}x",
        "é ñ",
        "q\"'q",
        "\0\t\r\n\\",
    ] {
        println!(
            "{:?} {} {} {}",
            s,
            s.escape_debug(),
            s.escape_default(),
            s.escape_unicode()
        );
    }
}
