trait Visitor {
    type Output;
    fn num(&mut self, n: f64) -> Self::Output;
    fn pair(&mut self, a: f64, b: f64) -> Self::Output;
}

struct Eval {
    calls: u32,
}

impl Visitor for Eval {
    type Output = Result<f64, String>;
    fn num(&mut self, n: f64) -> Self::Output {
        self.calls += 1;
        if n < 0.0 { Err(format!("negative {n}")) } else { Ok(n.sqrt()) }
    }
    fn pair(&mut self, a: f64, b: f64) -> Self::Output {
        let x = self.num(a)?;
        Ok(x + self.num(b)?)
    }
}

struct Find(Vec<f64>);

impl Visitor for Find {
    type Output = Option<usize>;
    fn num(&mut self, n: f64) -> Self::Output {
        self.0.iter().position(|&x| x == n)
    }
    fn pair(&mut self, a: f64, b: f64) -> Self::Output {
        let i = self.num(a)?;
        let j = self.num(b)?;
        Some(i.max(j))
    }
}

struct Log(Vec<String>);

impl Visitor for Log {
    type Output = ();
    fn num(&mut self, n: f64) {
        if n > 5.0 {
            return;
        }
        self.0.push(n.to_string());
    }
    fn pair(&mut self, a: f64, b: f64) -> Self::Output {
        self.num(a);
        self.num(b)
    }
}

fn run<V: Visitor>(v: &mut V) -> V::Output {
    v.pair(4.0, 9.0)
}

fn main() {
    let mut e = Eval { calls: 0 };
    println!("{:?} {:?} {:?}", e.pair(4.0, 9.0), e.pair(-1.0, 1.0), e.pair(1.0, -2.0));
    println!("{}", e.calls);
    let mut f = Find(vec![4.0, 9.0]);
    println!("{:?} {:?}", f.pair(4.0, 9.0), f.pair(1.0, 4.0));
    println!("{:?} {:?}", run(&mut f), run(&mut e));
    let mut l = Log(vec![]);
    run(&mut l);
    l.num(1.5);
    println!("{:?}", run(&mut l));
    println!("{:?}", l.0);
}
