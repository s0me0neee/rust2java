use std::collections::BTreeMap;
use std::error::Error;
use std::fmt::{self, Debug, Display};
use std::hash::Hash;

trait Entity: Clone + Debug {
    type Id: Copy + Eq + Ord + Hash + Display;
    const KIND: &'static str;
    fn id(&self) -> Self::Id;
    fn validate(&self) -> Result<(), String> {
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
struct User {
    id: u32,
    email: String,
    age: u8,
}

#[derive(Debug, Clone, PartialEq)]
struct Book {
    isbn: &'static str,
    title: String,
    copies: u16,
}

impl Entity for User {
    type Id = u32;
    const KIND: &'static str = "user";
    fn id(&self) -> u32 {
        self.id
    }
    fn validate(&self) -> Result<(), String> {
        if !self.email.contains('@') {
            return Err(format!("{:?} is not an email", self.email));
        }
        if self.age < 18 { Err(format!("age {} is too low", self.age)) } else { Ok(()) }
    }
}

impl Entity for Book {
    type Id = &'static str;
    const KIND: &'static str = "book";
    fn id(&self) -> Self::Id {
        self.isbn
    }
}

#[derive(Debug)]
enum RepoError<Id> {
    NotFound(Id),
    Duplicate(Id),
    Invalid { id: Id, reason: String },
}

impl<Id: Display> Display for RepoError<Id> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RepoError::NotFound(id) => write!(f, "{id} not found"),
            RepoError::Duplicate(id) => write!(f, "{id} already exists"),
            RepoError::Invalid { id, reason } => write!(f, "{id} is invalid: {reason}"),
        }
    }
}

impl<Id: Display + Debug> Error for RepoError<Id> {}

trait Repository<E: Entity> {
    fn insert(&mut self, entity: E) -> Result<(), RepoError<E::Id>>;
    fn get(&self, id: E::Id) -> Result<&E, RepoError<E::Id>>;
    fn update<F>(&mut self, id: E::Id, change: F) -> Result<E, RepoError<E::Id>>
    where
        F: FnOnce(&mut E);
    fn remove(&mut self, id: E::Id) -> Option<E>;
    fn all(&self) -> Vec<&E>;

    fn find_by<P: Fn(&E) -> bool>(&self, predicate: P) -> Vec<E> {
        self.all().into_iter().filter(|e| predicate(e)).cloned().collect()
    }
    fn describe(&self) -> String {
        format!("{} {}(s)", self.all().len(), E::KIND)
    }
}

struct MemoryRepo<E: Entity> {
    rows: BTreeMap<E::Id, E>,
    writes: usize,
}

impl<E: Entity> MemoryRepo<E> {
    fn new() -> Self {
        Self { rows: BTreeMap::new(), writes: 0 }
    }
}

impl<E: Entity> Repository<E> for MemoryRepo<E> {
    fn insert(&mut self, entity: E) -> Result<(), RepoError<E::Id>> {
        let id = entity.id();
        entity.validate().map_err(|reason| RepoError::Invalid { id, reason })?;
        if self.rows.contains_key(&id) {
            return Err(RepoError::Duplicate(id));
        }
        self.rows.insert(id, entity);
        self.writes += 1;
        Ok(())
    }

    fn get(&self, id: E::Id) -> Result<&E, RepoError<E::Id>> {
        self.rows.get(&id).ok_or(RepoError::NotFound(id))
    }

    fn update<F>(&mut self, id: E::Id, change: F) -> Result<E, RepoError<E::Id>>
    where
        F: FnOnce(&mut E),
    {
        let row = self.rows.get_mut(&id).ok_or(RepoError::NotFound(id))?;
        let mut draft = row.clone();
        change(&mut draft);
        if let Err(reason) = draft.validate() {
            return Err(RepoError::Invalid { id, reason });
        }
        *row = draft.clone();
        self.writes += 1;
        Ok(draft)
    }

    fn remove(&mut self, id: E::Id) -> Option<E> {
        self.rows.remove(&id)
    }

    fn all(&self) -> Vec<&E> {
        self.rows.values().collect()
    }
}

struct Library<R: Repository<Book>> {
    books: R,
    loans: Vec<(u32, &'static str)>,
}

impl<R: Repository<Book>> Library<R> {
    fn lend(&mut self, users: &impl Repository<User>, user: u32, isbn: &'static str) -> Result<u16, Box<dyn Error>> {
        let who = users.get(user)?;
        let book = self.books.get(isbn)?;
        if book.copies == 0 {
            return Err(format!("no copies of {} for {}", book.title, who.email).into());
        }
        let left = self.books.update(isbn, |b| b.copies -= 1)?.copies;
        self.loans.push((user, isbn));
        Ok(left)
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut users = MemoryRepo::<User>::new();
    users.insert(User { id: 2, email: "bob@x.org".into(), age: 44 })?;
    users.insert(User { id: 1, email: "ann@x.org".into(), age: 29 })?;
    for u in [User { id: 1, email: "dup@x".into(), age: 20 }, User { id: 3, email: "nope".into(), age: 20 }, User { id: 4, email: "kid@x".into(), age: 9 }] {
        if let Err(e) = users.insert(u) {
            println!("insert: {e}");
        }
    }
    println!("{:?}", users.update(1, |u| u.age += 1).unwrap());
    match users.update(2, |u| u.email.clear()) {
        Err(RepoError::Invalid { id, reason }) => println!("update {id}: {reason}"),
        other => println!("{other:?}"),
    }
    println!("{:?}", users.get(2)?);
    println!("{} after {} writes", users.describe(), users.writes);

    let mut books = MemoryRepo::new();
    books.insert(Book { isbn: "111", title: "Rust".to_string(), copies: 1 })?;
    books.insert(Book { isbn: "222", title: "Java".to_string(), copies: 5 })?;
    let mut library = Library { books, loans: vec![] };
    for (user, isbn) in [(1, "111"), (2, "111"), (9, "222"), (2, "333"), (2, "222")] {
        match library.lend(&users, user, isbn) {
            Ok(left) => println!("lent {isbn} to {user}, {left} left"),
            Err(e) => println!("refused: {e}"),
        }
    }
    println!("{:?}", library.books.find_by(|b| b.copies > 0));
    println!("{:?} {}", library.loans, library.books.describe());
    println!("{:?}", users.remove(2).map(|u| u.email));
    println!("{}", users.remove(2).is_none());
    users.get(77)?;
    println!("unreachable");
    Ok(())
}
