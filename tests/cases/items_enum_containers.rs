use std::collections::{BTreeMap, VecDeque};
#[derive(Debug, Clone, PartialEq)] enum Task { Todo { pri: u8 }, Doing(String, u32), Done }
impl Task { fn step(&mut self, who: &str) -> u32 { match self { Task::Todo { pri } => { let p = *pri as u32; *self = Task::Doing(who.to_string(), p); p } Task::Doing(w, n) => { w.push_str(who); *n += 1; if *n > 3 { *self = Task::Done; return 99; } *n } Task::Done => 0 } } }
struct Item { name: String, task: Task, sub: Option<Box<Task>>, hist: [Task; 2] }
struct Board { items: Vec<Item>, by: BTreeMap<String, Vec<Task>>, q: VecDeque<Task>, pairs: Vec<(Task, i32)>, grid: Vec<Vec<Option<Task>>> }
trait Worker { fn work(&self, t: &mut Task) -> u32; fn all(&self, ts: &mut [Task]) -> u32 { { let mut n = 0; for t in ts { n += self.work(t); } n } } } struct Bob; impl Worker for Bob { fn work(&self, t: &mut Task) -> u32 { t.step("bob") } }
impl Board {
    fn run(&mut self, i: usize) { self.items[i].task.step("a"); let it = &mut self.items[i]; it.task.step("b"); if let Some(s) = it.sub.as_mut() { s.step("s"); } if let Some(s) = &mut it.sub { s.step("t"); } it.hist[1].step("h"); for h in it.hist.iter_mut() { h.step("z"); } }
    fn maps(&mut self) { for (k, v) in self.by.iter_mut() { for t in v.iter_mut() { t.step(k); } v[0].step("0"); } if let Some(v) = self.by.get_mut("x") { v.push(Task::Todo { pri: 9 }); if let Some(t) = v.last_mut() { t.step("L"); } } for (t, n) in self.pairs.iter_mut() { *n += t.step("p") as i32; } for (t, _) in &mut self.pairs { *t = Task::Done; } }
    fn grid(&mut self) { for row in &mut self.grid { for c in row { if let Some(t) = c { if t.step("g") == 99 { *c = None; } } else { *c = Some(Task::Todo { pri: 1 }); } } } }
    fn queue(&mut self) -> usize { let mut n = 0; while let Some(mut t) = self.q.pop_front() { n += 1; if t.step("q") != 99 && t != Task::Done { self.q.push_back(t); } } n }
}
fn max_step(t: &mut Task, n: u32) -> u32 { let mut best = 0; for _ in 0..n { best = best.max(t.step("m")); } best }
fn main() {
    let it = |p| Item { name: "i".into(), task: Task::Todo { pri: p }, sub: Some(Box::new(Task::Todo { pri: 1 })), hist: [Task::Done, Task::Todo { pri: 2 }] };
    let mut b = Board { items: vec![it(1), it(2)], by: BTreeMap::from([("x".to_string(), vec![Task::Todo { pri: 0 }])]), q: VecDeque::from(vec![Task::Todo { pri: 1 }, Task::Done]), pairs: vec![(Task::Todo { pri: 5 }, 1)], grid: vec![vec![None, Some(Task::Doing("d".into(), 3))], vec![Some(Task::Todo { pri: 1 })]] };
    b.run(0); let i = &b.items[0]; println!("{} {:?} {:?} {:?}", i.name, i.task, i.sub, i.hist); b.maps(); println!("{:?} {:?}", b.by, b.pairs); println!("{}", b.queue()); b.grid(); println!("{:?}", b.grid); b.grid(); println!("{:?}", b.grid);
    let mut t = Task::Todo { pri: 1 }; println!("{}", max_step(&mut t, 2)); println!("{t:?}"); let copy = t.clone(); t.step("!"); println!("{copy:?} {t:?} {}", copy == t); let w = Bob; println!("{}", w.work(&mut t)); let mut arr = vec![Task::Todo { pri: 3 }, Task::Done]; println!("{}", w.all(&mut arr)); println!("{arr:?}");
    let d: Box<dyn Worker> = Box::new(Bob); println!("{}", d.work(&mut arr[0])); let done = arr.iter().filter(|t| matches!(t, Task::Done)).count(); println!("{done}"); arr.retain(|t| *t != Task::Done); println!("{arr:?}"); let mut o = Some(Task::Todo { pri: 7 }); if let Some(ref mut t) = o { t.step("r"); } println!("{o:?}"); let t2 = o.take().unwrap(); println!("{t2:?} {o:?}");
}
