pub mod geo;
pub const LIMIT: usize = 3;
pub fn hello(n: &str) -> String {
    format!("hello {n}")
}
pub struct Stack<T> {
    v: Vec<T>,
}
impl<T: Clone> Stack<T> {
    pub fn new() -> Self {
        Stack { v: Vec::new() }
    }
    pub fn push(&mut self, t: T) {
        if self.v.len() < LIMIT {
            self.v.push(t);
        }
    }
    pub fn top(&self) -> Option<T> {
        self.v.last().cloned()
    }
}
impl<T: Clone> Default for Stack<T> {
    fn default() -> Self {
        Self::new()
    }
}
