use std::fmt::Debug;
#[derive(Debug, Clone, PartialEq)]
struct P {
    x: i32,
}
#[derive(Debug)]
struct W<T> {
    v: T,
    list: Vec<T>,
    o: Option<T>,
}
#[derive(Debug)]
enum E {
    A,
    B(i32),
}
#[derive(Debug)]
enum U {
    X,
    Y,
}
fn show<T: Debug>(t: T) {
    println!("{t:?} {:?}", vec![&t]);
}
fn show_dyn(t: &dyn Debug) {
    println!("{t:?}");
}
fn show_all(ts: &[Box<dyn Debug>]) {
    for t in ts {
        print!("{t:?};");
    }
    println!();
}
fn opt<T: Debug>(t: Option<T>) -> String {
    format!("{:?}", t)
}
fn main() {
    show(P { x: 1 });
    show(E::B(2));
    show(E::A);
    show(U::X);
    show("s");
    show('c');
    show(1.0);
    show(vec!["a"]);
    show((1, "b"));
    show(Some("z"));
    show_dyn(&P { x: 2 });
    show_dyn(&"q");
    show_dyn(&vec![P { x: 3 }]);
    show_all(&[
        Box::new(P { x: 1 }),
        Box::new(U::Y),
        Box::new(2.5),
        Box::new("k"),
    ]);
    println!(
        "{:?}",
        W {
            v: P { x: 4 },
            list: vec![P { x: 5 }],
            o: Some(P { x: 6 })
        }
    );
    println!(
        "{:?}",
        W {
            v: "t",
            list: vec!["u"],
            o: None
        }
    );
    println!("{} {}", opt(Some(P { x: 7 })), opt(Some("w")));
    assert_eq!(P { x: 1 }, P { x: 1 });
    println!(
        "{:?} {:#?}",
        W {
            v: 1.0,
            list: vec![2.0],
            o: Some(3.0)
        },
        W {
            v: U::X,
            list: vec![],
            o: None
        }
    );
}
