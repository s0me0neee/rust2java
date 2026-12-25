fn fill<T: Clone>(v: &mut Vec<T>, x: T) { for s in v.iter_mut() { *s = x.clone(); } }
fn first<T: Clone>(v: &mut [T], x: &T) { if let Some(f) = v.first_mut() { *f = x.clone(); } if let Some(f) = v.get_mut(1) { *f = x.clone(); } }
fn main() { let mut v = vec![1, 2, 3]; fill(&mut v, 7); println!("{v:?}"); let mut w = vec!["a".to_string(), "b".to_string(), "c".to_string()]; first(&mut w, &"z".to_string()); println!("{w:?}"); }
