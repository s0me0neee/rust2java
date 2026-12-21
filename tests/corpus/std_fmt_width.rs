use std::fmt;

struct Table {
    rows: Vec<(String, u32, f64)>,
}

impl fmt::Display for Table {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        writeln!(f, "+{:-<10}+{:->6}+{:-^10}+", "", "", "")?;
        writeln!(f, "|{:<10}|{:>6}|{:^10}|", "item", "qty", "price")?;
        for (name, q, price) in &self.rows {
            writeln!(f, "|{:<10}|{:>6}|{:^10.2}|", name, q, price)?;
        }
        write!(f, "+{}+", "=".repeat(28))
    }
}

struct Hex(u32);

impl fmt::Display for Hex {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "0x{:04X}", self.0)
    }
}

fn main() {
    let t = Table {
        rows: vec![("apple".into(), 3, 0.5), ("melon".into(), 1, 2.25), ("fig".into(), 12, 0.126)],
    };
    println!("{t}");

    let n = 255;
    println!("[{n:5}] [{n:<5}] [{n:^5}] [{n:05}] [{n:+}]");
    println!("[{:x}] [{:X}] [{:#x}] [{:o}] [{:#o}] [{:b}] [{:#010b}]", n, n, n, n, n, n, n);
    println!("[{:>8.3}] [{:<8.1}] [{:+.2}] [{:08.2}]", 3.14159, 2.0, 1.5, -2.25);
    println!("[{:*^9}] [{:#>4}] [{:_<6}]", "mid", 7, "ab");
    let w = 7;
    let prec = 2;
    println!("[{:w$}] [{:>w$.prec$}]", 42, 1.23456);
    println!("[{:>1$}]", "x", 4);
    println!("[{:.*}]", 3, 2.718281828);
    println!("{} {}", Hex(48879), Hex(10));
    println!("[{:>8}]", format!("{}", Hex(1)));
    println!("{0} {1} {0} {name}", "a", "b", name = "c");
    println!("{{literal}} {}%", 50);
    println!("{:?} {:?} {:?}", "quote\"d", 'c', "tab\t");
    println!("{:?}", (1, "two", 3.0, [4u8, 5], Some(-6)));
    println!("{:?} {:?}", 1.0f64, 0.1 + 0.2);
    println!("{} {}", 1.0f64, 1e21f64);
    println!("{} {}", 1e-7f64, f64::MAX);
    println!("{} {} {}", f64::NAN, f64::INFINITY, -f64::INFINITY);
    println!("{:e} {:e}", 1234.5f64, 0.00042f64);
    println!("{}", i64::MIN);
    println!("{:>6}|{:<6}|", true, false);
    println!("{:5}|{:<3}|", 'x', 'y');
    let items = ["a", "bb", "ccc"];
    for (i, it) in items.iter().enumerate() {
        println!("{:>width$}{}", "", it, width = i * 2);
    }
    let s = format!("{:-^20}", " END ");
    print!("{s}");
    print!("\n");
    eprintln!("this goes to stderr");
}
