use std::cmp::Reverse;
use std::collections::{BinaryHeap, BTreeSet, HashMap};
use std::ops::{Index, IndexMut, Range, RangeInclusive, Sub};
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
struct TaskId(usize);
#[derive(Debug, Clone)]
struct Task { id: TaskId, name: &'static str, len: u32, needs: Vec<TaskId> }
struct Plan { spans: Vec<Range<u32>> }
impl Index<TaskId> for Plan { type Output = Range<u32>; fn index(&self, t: TaskId) -> &Range<u32> { &self.spans[t.0] } }
impl IndexMut<TaskId> for Plan { fn index_mut(&mut self, t: TaskId) -> &mut Range<u32> { &mut self.spans[t.0] } }
#[derive(Debug, Clone, Copy, PartialEq)]
struct Day(i32);
impl Sub for Day { type Output = i32; fn sub(self, o: Day) -> i32 { self.0 - o.0 } }
fn schedule(tasks: &[Task], workers: usize) -> Result<Plan, Vec<TaskId>> {
    let mut plan = Plan { spans: vec![0..0; tasks.len()] };
    let mut free: BinaryHeap<Reverse<u32>> = (0..workers).map(|_| Reverse(0)).collect();
    let mut waiting: BTreeSet<TaskId> = tasks.iter().map(|t| t.id).collect();
    let mut done: HashMap<TaskId, u32> = HashMap::new();
    while !waiting.is_empty() {
        let ready = waiting.iter().copied().filter(|id| tasks[id.0].needs.iter().all(|n| done.contains_key(n))).min_by_key(|id| {
            let at = tasks[id.0].needs.iter().map(|n| done[n]).max().unwrap_or(0);
            (at, *id)
        });
        let Some(id) = ready else { return Err(waiting.into_iter().collect()) };
        let Reverse(at) = free.pop().expect("a worker");
        let after = tasks[id.0].needs.iter().map(|n| done[n]).max().unwrap_or_default();
        let start = at.max(after);
        plan[id] = start..start + tasks[id.0].len;
        done.insert(id, plan[id].end);
        free.push(Reverse(plan[id].end));
        waiting.remove(&id);
    }
    Ok(plan)
}
fn bar(r: &Range<u32>, width: u32) -> String { (0..width).map(|x| if r.contains(&x) { '#' } else { '.' }).collect() }
fn weekdays(r: RangeInclusive<i32>) -> usize { r.filter(|d| !matches!(d.rem_euclid(7), 5 | 6)).count() }
fn main() {
    let t = |i: usize, name, len, needs: &[usize]| Task { id: TaskId(i), name, len, needs: needs.iter().map(|&n| TaskId(n)).collect() };
    let tasks = vec![t(0, "dig", 3, &[]), t(1, "pour", 2, &[0]), t(2, "order", 4, &[]), t(3, "frame", 5, &[1, 2]), t(4, "wire", 2, &[3]), t(5, "paint", 1, &[3])];
    for workers in 1..=3 {
        let plan = schedule(&tasks, workers).unwrap_or_else(|_| panic!("cycle"));
        let end = plan.spans.iter().map(|r| r.end).max().unwrap();
        println!("{workers} worker(s): {end} days");
        for t in &tasks { println!("  {:<6}|{}| {:?}", t.name, bar(&plan[t.id], end), plan[t.id]); }
        let idle: u32 = workers as u32 * end - plan.spans.iter().map(|r| r.len() as u32).sum::<u32>();
        println!("  idle {idle}");
    }
    let bad = vec![t(0, "a", 1, &[1]), t(1, "b", 1, &[0])];
    match schedule(&bad, 1) { Ok(_) => println!("?"), Err(ids) => println!("stuck: {ids:?}") }
    let mut p = schedule(&tasks, 2).ok().unwrap();
    p[TaskId(5)].end += 2;
    println!("{:?} {} {}", p[TaskId(5)], weekdays(1..=14), Day(9) - Day(4));
}
