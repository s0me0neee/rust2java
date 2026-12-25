use std::collections::VecDeque;

struct P {
    q: VecDeque<&'static str>,
    log: Vec<String>,
}

impl P {
    fn new(s: &'static str) -> Self {
        P { q: s.split(' ').collect(), log: vec![] }
    }
    fn eat(&mut self, w: &str) -> bool {
        self.log.push(format!("eat {w}"));
        if self.q.front() == Some(&w) {
            self.q.pop_front();
            true
        } else {
            false
        }
    }
    fn num(&mut self) -> Result<i32, String> {
        self.log.push("num".into());
        let w = self.q.pop_front().ok_or("end")?;
        w.parse().map_err(|_| format!("bad {w}"))
    }
    fn opt(&mut self) -> Result<Option<i32>, String> {
        let v = if self.eat("=") { Some(self.num()?) } else { None };
        Ok(v)
    }
    fn tail(&mut self) -> Result<i32, String> {
        if self.eat("-") { Ok(-self.num()?) } else if self.eat("+") { Ok(self.num()?) } else { Ok(0) }
    }
    fn both(&mut self) -> Result<bool, String> {
        Ok(self.eat("a") && self.num()? > 1 || self.eat("b"))
    }
    fn arg(&mut self) -> Result<String, String> {
        Ok(format!("{}/{}", if self.eat("x") { self.num()? + 1 } else { 7 }, self.q.len()))
    }
    fn pick(&mut self, on: bool) -> i32 {
        let v = if on {
            i32::abs({
                self.log.push("abs".into());
                -4
            })
        } else {
            self.q.len() as i32
        };
        let w = if on { 0 } else { 1 + match self.q.pop_back() { Some(s) if s == "o" => { self.log.push("o".into()); 5 } Some(_) => 6, None => 7 } };
        v * 10 + w
    }
}

fn bump(n: &mut i32) -> i32 {
    *n += 1;
    *n
}

fn main() {
    for s in ["= 5", "5 =", "=", "= x"] {
        let mut p = P::new(s);
        println!("{:?} {:?} {:?}", p.opt(), p.log, p.q);
    }
    for s in ["- 5", "+ 6", "5"] {
        let mut p = P::new(s);
        println!("{:?} {:?} {:?}", p.tail(), p.log, p.q);
    }
    for s in ["a 5", "a 1 b", "b", "a", "x 1 2"] {
        let mut p = P::new(s);
        println!("{:?} {:?} {:?}", p.both(), p.arg(), p.log);
    }
    let mut p = P::new("m n o");
    println!("{} {:?}", p.pick(false), p.q);
    println!("{} {:?} {:?}", p.pick(true), p.q, p.log);
    let mut n = 0;
    let r = if n > 0 { bump(&mut n) } else { 100 };
    let ok = n > 0 && bump(&mut n) > 0;
    let either = n == 0 || bump(&mut n) > 0;
    println!("{r} {ok} {either} {n}");
}
