use std::fmt::Debug;

trait Rule<T: ?Sized> {
    fn check(&self, value: &T) -> Result<(), String>;

    fn and<R: Rule<T>>(self, other: R) -> And<Self, R>
    where
        Self: Sized,
    {
        And(self, other)
    }

    fn or<R: Rule<T>>(self, other: R) -> Or<Self, R>
    where
        Self: Sized,
    {
        Or(self, other)
    }

    fn named(self, name: &str) -> Named<Self>
    where
        Self: Sized,
    {
        Named { name: name.to_string(), rule: self }
    }
}

struct And<A, B>(A, B);
struct Or<A, B>(A, B);
struct Named<R> {
    name: String,
    rule: R,
}

impl<T: ?Sized, A: Rule<T>, B: Rule<T>> Rule<T> for And<A, B> {
    fn check(&self, value: &T) -> Result<(), String> {
        self.0.check(value)?;
        self.1.check(value)
    }
}

impl<T: ?Sized, A: Rule<T>, B: Rule<T>> Rule<T> for Or<A, B> {
    fn check(&self, value: &T) -> Result<(), String> {
        self.0.check(value).or_else(|a| self.1.check(value).map_err(|b| format!("{a} or {b}")))
    }
}

impl<T: ?Sized, R: Rule<T>> Rule<T> for Named<R> {
    fn check(&self, value: &T) -> Result<(), String> {
        self.rule.check(value).map_err(|e| format!("{}: {e}", self.name))
    }
}

struct Length {
    min: usize,
    max: usize,
}

impl Rule<str> for Length {
    fn check(&self, value: &str) -> Result<(), String> {
        let n = value.chars().count();
        match n {
            n if n < self.min => Err(format!("needs at least {} characters", self.min)),
            n if n > self.max => Err(format!("allows at most {} characters", self.max)),
            _ => Ok(()),
        }
    }
}

struct Where<F>(F, &'static str);

impl<T: ?Sized, F: Fn(&T) -> bool> Rule<T> for Where<F> {
    fn check(&self, value: &T) -> Result<(), String> {
        if (self.0)(value) { Ok(()) } else { Err(self.1.to_string()) }
    }
}

struct OneOf<T>(Vec<T>);

impl<T: PartialEq + Debug> Rule<T> for OneOf<T> {
    fn check(&self, value: &T) -> Result<(), String> {
        self.0.contains(value).then_some(()).ok_or_else(|| format!("{value:?} is not one of {:?}", self.0))
    }
}

#[derive(Debug)]
struct User {
    name: String,
    email: String,
    age: u32,
    role: &'static str,
}

struct Field<T: ?Sized> {
    get: fn(&User) -> &T,
    rule: Box<dyn Rule<T>>,
}

fn validate(user: &User, texts: &[Field<str>], ages: &[Field<u32>]) -> Vec<String> {
    let mut errors: Vec<String> = texts.iter().filter_map(|f| f.rule.check((f.get)(user)).err()).collect();
    errors.extend(ages.iter().filter_map(|f| f.rule.check((f.get)(user)).err()));
    errors
}

fn main() {
    let texts: Vec<Field<str>> = vec![
        Field {
            get: |u| &u.name,
            rule: Box::new(
                Length { min: 2, max: 8 }.and(Where(|s: &str| s.chars().all(char::is_alphabetic), "must be letters")).named("name"),
            ),
        },
        Field {
            get: |u| u.email.as_str(),
            rule: Box::new(Where(|s: &str| s.contains('@'), "must contain @").or(Where(|s: &str| s == "none", "must be none")).named("email")),
        },
    ];
    let ages = [Field { get: |u| &u.age, rule: Box::new(Where(|a: &u32| (18..=120).contains(a), "must be 18 to 120").named("age")) }];
    let roles = OneOf(vec!["admin", "guest"]);
    let users = [
        User { name: "Ann".into(), email: "ann@x.org".into(), age: 30, role: "admin" },
        User { name: "B".into(), email: "none".into(), age: 17, role: "guest" },
        User { name: "Constantine".into(), email: "nope".into(), age: 121, role: "root" },
        User { name: "D4ve".into(), email: "@".into(), age: 18, role: "guest" },
    ];
    for u in &users {
        let mut errors = validate(u, &texts, &ages);
        if let Err(e) = roles.check(&u.role) {
            errors.push(e);
        }
        if errors.is_empty() {
            println!("{} ok", u.name);
        } else {
            println!("{}:", u.name);
            errors.iter().for_each(|e| println!("  - {e}"));
        }
    }
    println!("{:?}", users.iter().map(|u| u.age).max());
}
