use crate::job::Job;

// Hands out references to numbers and Strings it holds.
pub struct Shelf<T> {
    pub items: Vec<T>,
}

impl<T> Shelf<T> {
    pub fn new(items: Vec<T>) -> Self {
        Shelf { items }
    }

    pub fn top(&mut self) -> Option<&mut T> {
        self.items.last_mut()
    }

    pub fn replace(&mut self, at: usize, item: T) {
        if let Some(slot) = self.items.get_mut(at) {
            *slot = item;
        }
    }
}

pub struct Stats {
    pub done: u32,
    pub label: String,
}

impl Stats {
    pub fn done_mut(&mut self) -> &mut u32 {
        &mut self.done
    }

    pub fn label_mut(&mut self) -> &mut String {
        &mut self.label
    }

    pub fn count(&mut self, job: &Job) {
        if *job == Job::Finished {
            *self.done_mut() += 1;
        }
    }
}

pub fn set<T>(place: &mut T, value: T) -> T {
    std::mem::replace(place, value)
}
