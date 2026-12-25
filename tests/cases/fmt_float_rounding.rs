struct Avg {
    name: &'static str,
    value: f64,
}

fn show(xs: &[f64]) -> String {
    xs.iter().map(|x| format!("{x:.1}")).collect::<Vec<_>>().join(" ")
}

fn main() {
    for x in [1.005, 2.675, 0.15, 0.125, 0.375, -0.0, -0.04, 0.5, 1.5, 2.5, 1e21, 1e-7] {
        println!("{x:.0} {x:.1} {x:.2} {x:.3} {:.2?}", x);
    }
    let f = 0.15f32;
    println!("{f:.1} {:.2} {:.3}", 2.675f32, 1.0005f32);
    let (w, p) = (9, 2);
    println!("[{:8.2}] [{:<8.2}] [{:^8.2}] [{:>+8.2}] [{:08.2}] [{:*>8.1}]", 1.005, 1.005, 1.005, 1.005, -1.005, 0.25);
    println!("[{:w$.p$}] [{:.*}] [{:.p$}%]", 2.675, 1, 0.45, 12.345);
    println!("{:+.1} {:+.1} {:+.2}", 0.25, -0.25, 0.0);
    println!("{:.1} {:.2} {:6.1} {:<6.1}|", f64::NAN, f64::INFINITY, f64::NEG_INFINITY, f64::NAN);
    println!("{:.1?} {:.2?} {:6.1?}", vec![0.25, 0.35], Some(1.005), (0.15, 2.5));
    println!("{}", show(&[0.05, 0.25, 0.35]));
    let rows = [Avg { name: "a", value: 7.0 / 8.0 }, Avg { name: "bb", value: 1.0 / 3.0 }];
    for r in &rows {
        println!("{:<4}{:>7.2}{:>5.0}%", r.name, r.value, r.value * 100.0);
    }
    let total: f64 = rows.iter().map(|r| r.value).sum();
    println!("total {:.3}, mean {:.1}%", total, 100.0 * total / rows.len() as f64);
    let best = rows.iter().map(|r| r.value).fold(f64::MIN, f64::max);
    println!("{}", if best > 0.5 { format!("{best:.1}") } else { String::new() });
}
