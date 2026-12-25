use std::fmt;

struct Digits(Vec<u8>);

impl fmt::Display for Digits {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut it = self.0.iter().rev();
        let mut text = match it.next() {
            Some(d) => d.to_string(),
            None => return f.pad_integral(true, "", "0"),
        };
        for d in it {
            if *d > 9 {
                return f.pad_integral(false, "", &d.to_string());
            }
            text += &d.to_string();
        }
        if text.len() > 5 {
            return f.pad_integral(true, "", "99999");
        }
        f.pad_integral(true, "", &text)
    }
}

fn main() {
    for v in [vec![], vec![1, 2], vec![10, 2], vec![1; 9], vec![3, 0]] {
        println!("[{}] [{:>6}] [{:<4}]", Digits(v.clone()), Digits(v.clone()), Digits(v));
    }
}
