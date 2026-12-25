// The state pattern from the book, extended: each state is a type behind Box<dyn State>.
use std::fmt::Debug;

trait State: Debug {
    fn name(&self) -> &'static str;
    fn submit(self: Box<Self>) -> Box<dyn State>;
    fn approve(self: Box<Self>, by: &str) -> Box<dyn State>;
    fn reject(self: Box<Self>) -> Box<dyn State>;
    fn visible<'a>(&self, _text: &'a str) -> &'a str {
        ""
    }
    fn editable(&self) -> bool {
        false
    }
}

#[derive(Debug)]
struct Draft {
    revision: u32,
}
#[derive(Debug)]
struct Review {
    revision: u32,
    approvals: Vec<String>,
}
#[derive(Debug)]
struct Published;

impl State for Draft {
    fn name(&self) -> &'static str {
        "draft"
    }
    fn submit(self: Box<Self>) -> Box<dyn State> {
        Box::new(Review { revision: self.revision, approvals: Vec::new() })
    }
    fn approve(self: Box<Self>, _by: &str) -> Box<dyn State> {
        self
    }
    fn reject(self: Box<Self>) -> Box<dyn State> {
        self
    }
    fn editable(&self) -> bool {
        true
    }
}

impl State for Review {
    fn name(&self) -> &'static str {
        "review"
    }
    fn submit(self: Box<Self>) -> Box<dyn State> {
        self
    }
    fn approve(mut self: Box<Self>, by: &str) -> Box<dyn State> {
        if !self.approvals.iter().any(|a| a == by) {
            self.approvals.push(by.to_string());
        }
        if self.approvals.len() >= 2 { Box::new(Published) } else { self }
    }
    fn reject(self: Box<Self>) -> Box<dyn State> {
        Box::new(Draft { revision: self.revision + 1 })
    }
    fn visible<'a>(&self, text: &'a str) -> &'a str {
        text.split('.').next().unwrap_or(text)
    }
}

impl State for Published {
    fn name(&self) -> &'static str {
        "published"
    }
    fn submit(self: Box<Self>) -> Box<dyn State> {
        self
    }
    fn approve(self: Box<Self>, _: &str) -> Box<dyn State> {
        self
    }
    fn reject(self: Box<Self>) -> Box<dyn State> {
        self
    }
    fn visible<'a>(&self, text: &'a str) -> &'a str {
        text
    }
}

struct Post {
    state: Option<Box<dyn State>>,
    content: String,
    history: Vec<&'static str>,
}

impl Post {
    fn new() -> Post {
        Post { state: Some(Box::new(Draft { revision: 1 })), content: String::new(), history: vec!["draft"] }
    }

    fn write(&mut self, text: &str) -> bool {
        let ok = self.state.as_ref().unwrap().editable();
        if ok {
            self.content.push_str(text);
        }
        ok
    }

    fn apply(&mut self, step: impl FnOnce(Box<dyn State>) -> Box<dyn State>) -> &mut Self {
        if let Some(state) = self.state.take() {
            let next = step(state);
            if self.history.last() != Some(&next.name()) {
                self.history.push(next.name());
            }
            self.state = Some(next);
        }
        self
    }

    fn content(&self) -> &str {
        self.state.as_ref().map_or("", |s| s.visible(&self.content))
    }
}

fn main() {
    let mut post = Post::new();
    println!("write: {}", post.write("Hello there. "));
    println!("[{}]", post.content());
    post.apply(|s| s.submit());
    println!("write in review: {}", post.write("ignored"));
    println!("[{}] {:?}", post.content(), post.state);
    post.apply(|s| s.approve("ann")).apply(|s| s.approve("ann"));
    println!("{:?}", post.state.as_ref().unwrap());
    post.apply(|s| s.reject());
    println!("{:?}", post.state);
    post.write("General Kenobi.");
    post.apply(|s| s.submit()).apply(|s| s.approve("ann")).apply(|s| s.approve("bob")).apply(|s| s.reject());
    println!("[{}] {:?}", post.content(), post.state);
    println!("{}", post.history.join(" -> "));
}
