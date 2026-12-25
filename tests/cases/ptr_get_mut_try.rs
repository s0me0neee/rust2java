use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Debug, Clone, PartialEq)]
enum Value {
    Num(i64),
    List(Rc<RefCell<Vec<Value>>>),
}

struct Env {
    vars: RefCell<HashMap<String, Value>>,
    counts: RefCell<HashMap<String, i32>>,
    parent: Option<Rc<Env>>,
}

impl Env {
    fn set(&self, name: &str, value: Value) -> Result<(), String> {
        if let Some(slot) = self.vars.borrow_mut().get_mut(name) {
            *slot = value;
            return Ok(());
        }
        match &self.parent {
            Some(p) => p.set(name, value),
            None => Err(format!("undefined {name}")),
        }
    }
    fn bump(&self, name: &str) -> i32 {
        match self.counts.borrow_mut().get_mut(name) {
            Some(n) => {
                *n += 1;
                *n
            }
            None => -1,
        }
    }
}

fn next(log: &mut Vec<i32>, v: i32) -> i32 {
    log.push(v);
    v * 10
}

fn store(list: &Value, at: usize, v: Value) -> Result<usize, String> {
    let Value::List(items) = list else { return Err("not a list".into()) };
    let mut items = items.borrow_mut();
    let len = items.len();
    *items.get_mut(at).ok_or(format!("index {at} of {len}"))? = v;
    Ok(len)
}

fn put(v: &mut Vec<i32>, i: usize, log: &mut Vec<i32>) -> Option<i32> {
    *v.get_mut(i + 1)? = next(log, i as i32);
    *v.last_mut()? += 1;
    v.first().copied()
}

fn add(m: &mut HashMap<&'static str, i32>, k: &'static str) -> Result<i32, String> {
    *m.get_mut(k).ok_or_else(|| format!("no {k}"))? += 5;
    Ok(m[k])
}

fn main() {
    let root = Rc::new(Env {
        vars: RefCell::new(HashMap::from([("x".to_string(), Value::Num(1))])),
        counts: RefCell::new(HashMap::from([("x".to_string(), 0)])),
        parent: None,
    });
    let child = Env { vars: RefCell::new(HashMap::new()), counts: RefCell::new(HashMap::new()), parent: Some(Rc::clone(&root)) };
    println!("{:?} {:?}", child.set("x", Value::Num(7)), child.set("y", Value::Num(0)));
    println!("{:?} {} {} {}", root.vars.borrow()["x"], root.bump("x"), root.bump("x"), child.bump("x"));
    let list = Value::List(Rc::new(RefCell::new(vec![Value::Num(1), Value::Num(2)])));
    println!("{:?} {:?} {:?}", store(&list, 1, Value::Num(9)), store(&list, 2, Value::Num(0)), store(&Value::Num(1), 0, Value::Num(0)));
    println!("{list:?}");
    let mut v = vec![1, 2, 3];
    let mut log = vec![];
    println!("{:?} {:?} {v:?} {log:?}", put(&mut v, 0, &mut log), put(&mut v, 5, &mut log));
    let mut m = HashMap::from([("a", 1)]);
    println!("{:?} {:?} {:?}", add(&mut m, "a"), add(&mut m, "b"), m);
}
