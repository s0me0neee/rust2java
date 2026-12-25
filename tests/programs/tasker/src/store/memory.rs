use super::{Store, StoreError};
use crate::model::{Priority, Status, Task, TaskId};
use std::collections::{BTreeMap, HashMap};

pub struct MemoryStore {
    tasks: BTreeMap<TaskId, Task>,
    deps: Vec<(TaskId, TaskId)>,
    next: u32,
}

#[derive(Clone, Copy, PartialEq)]
enum Mark {
    Visiting,
    Finished,
}

impl MemoryStore {
    pub fn new() -> Self {
        MemoryStore { tasks: BTreeMap::new(), deps: Vec::new(), next: 1 }
    }

    fn visit(&self, id: TaskId, marks: &mut HashMap<TaskId, Mark>, stack: &mut Vec<TaskId>, order: &mut Vec<TaskId>) -> Result<(), StoreError> {
        match marks.get(&id) {
            Some(Mark::Finished) => return Ok(()),
            Some(Mark::Visiting) => {
                let start = stack.iter().position(|s| *s == id).unwrap_or(0);
                return Err(StoreError::Cycle(stack[start..].to_vec()));
            }
            None => {}
        }
        marks.insert(id, Mark::Visiting);
        stack.push(id);
        for &(_, on) in self.deps.iter().filter(|(t, _)| *t == id) {
            self.visit(on, marks, stack, order)?;
        }
        stack.pop();
        marks.insert(id, Mark::Finished);
        if self.tasks[&id].status != Status::Done {
            order.push(id);
        }
        Ok(())
    }
}

impl Store for MemoryStore {
    fn add(&mut self, title: String, priority: Priority, tags: Vec<String>) -> Result<TaskId, StoreError> {
        if title.is_empty() {
            return Err(StoreError::EmptyTitle);
        }
        let id = TaskId(self.next);
        self.next += 1;
        self.tasks.insert(id, Task { id, title, priority, tags: tags.into_iter().collect(), status: Status::Open });
        Ok(id)
    }

    fn get_mut(&mut self, id: TaskId) -> Result<&mut Task, StoreError> {
        self.tasks.get_mut(&id).ok_or(StoreError::NoSuchTask(id))
    }

    fn link(&mut self, task: TaskId, on: TaskId) -> Result<(), StoreError> {
        if !self.tasks.contains_key(&on) {
            return Err(StoreError::NoSuchTask(on));
        }
        let entry = self.get_mut(task)?;
        match &mut entry.status {
            Status::Blocked { by } if by.contains(&on) => return Ok(()),
            Status::Blocked { by } => by.push(on),
            status => *status = Status::Blocked { by: vec![on] },
        }
        self.deps.push((task, on));
        Ok(())
    }

    fn plan(&self) -> Result<Vec<TaskId>, StoreError> {
        let mut marks = HashMap::new();
        let mut order = Vec::new();
        for &id in self.tasks.keys() {
            self.visit(id, &mut marks, &mut Vec::new(), &mut order)?;
        }
        Ok(order)
    }

    fn iter(&self) -> Box<dyn Iterator<Item = &Task> + '_> {
        Box::new(self.tasks.values())
    }
}
