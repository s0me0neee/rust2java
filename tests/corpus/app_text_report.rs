fn thousands(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

fn bar(value: f64, max: f64, width: usize) -> String {
    let filled = ((value / max) * width as f64).round() as usize;
    format!("{}{}", "#".repeat(filled), ".".repeat(width - filled))
}

fn main() {
    let rows = [("north", 1_234_567u64, 0.125), ("south", 98_000, 0.5), ("east", 7, 0.875), ("west", 45_678, 1.0)];
    let name_w = rows.iter().map(|r| r.0.len()).max().unwrap() + 2;
    let max = rows.iter().map(|r| r.1).max().unwrap() as f64;
    println!("{:<name_w$}|{:>12}|{:>8}|{}", "region", "sales", "share", "chart", name_w = name_w);
    println!("{}", "-".repeat(name_w + 34));
    for (name, sales, share) in rows {
        let pct = share * 100.0;
        println!("{name:<name_w$}|{:>12}|{pct:>7.1}%|{}", thousands(sales), bar(sales as f64, max, 10));
    }
    let prec = 3;
    let pi = std::f64::consts::PI;
    println!("{:.*} {:.prec$} {:+.2} {:08.3}", 2, pi, pi, pi, -pi);
    println!("[{:^9}] [{:*<7}] [{:->6}] [{:#06x}] [{:#b}]", "mid", "ab", 42, 255, 5);
    let hex: String = (0..16u32).filter_map(|d| std::char::from_digit(d, 16)).collect();
    let snow = char::from_u32(0x2744).unwrap_or('?');
    println!("{} {} {:?}", hex.to_uppercase(), snow, char::from_u32(0xD800));
    for chunk in hex.as_bytes().chunks_exact(5) {
        print!("{} ", String::from_utf8_lossy(chunk));
    }
    println!("rem={}", hex.as_bytes().chunks_exact(5).remainder().len());
    let width = 6;
    for n in [3.14159, 2.0, 100.5] {
        print!("{:>width$.2}|", n, width = width);
    }
    println!();
}
