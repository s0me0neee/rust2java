use crate::model::Item;

pub trait Label {
    fn label() -> String;
}

impl Label for Item {
    fn label() -> String {
        "item".to_string()
    }
}

pub fn tag<T: Label>() -> String {
    T::label().to_uppercase()
}

pub fn first_or<T: Default + Clone>(v: &[T]) -> T {
    v.first().cloned().unwrap_or_default()
}

pub fn apply3(f: impl Fn(i32, i32, i32) -> i32) -> i32 {
    f(1, 2, 3)
}
