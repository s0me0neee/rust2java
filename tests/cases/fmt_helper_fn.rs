use std::fmt::{self, Display, Formatter, Write};

struct Tree {
    name: String,
    kids: Vec<Tree>,
}

fn indent(f: &mut Formatter<'_>, depth: usize) -> fmt::Result {
    for _ in 0..depth {
        f.write_str("  ")?;
    }
    Ok(())
}

impl Tree {
    fn show(&self, f: &mut fmt::Formatter, depth: usize) -> fmt::Result {
        indent(f, depth)?;
        writeln!(f, "- {}", self.name)?;
        for k in &self.kids {
            k.show(f, depth + 1)?;
        }
        Ok(())
    }
}

impl Display for Tree {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        self.show(f, 0)
    }
}

struct Csv(Vec<i32>);

impl Display for Csv {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        fn go(items: &[i32], f: &mut Formatter<'_>) -> fmt::Result {
            match items {
                [] => Ok(()),
                [last] => write!(f, "{last}"),
                [first, rest @ ..] => {
                    write!(f, "{first},")?;
                    go(rest, f)
                }
            }
        }
        f.write_char('<')?;
        go(&self.0, f)?;
        f.write_char('>')
    }
}

fn main() {
    let leaf = |n: &str| Tree { name: n.to_string(), kids: vec![] };
    let t = Tree { name: "root".into(), kids: vec![Tree { name: "a".into(), kids: vec![leaf("b"), leaf("c")] }, leaf("d")] };
    print!("{t}");
    println!("{} {}", Csv(vec![1, 2, 3]), Csv(vec![]));
}
