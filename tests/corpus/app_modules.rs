mod config {
    pub const MAX_USERS: usize = 3;
    pub static GREETING: &str = "welcome";

    pub fn banner(name: &str) -> String {
        format!("{}, {}!", GREETING, name)
    }
}

mod accounts {
    use super::config::MAX_USERS;

    #[derive(Debug, Clone, PartialEq)]
    pub enum Role {
        Admin,
        Member { since: u32 },
        Guest,
    }

    #[derive(Debug)]
    pub struct User {
        pub name: String,
        pub role: Role,
        login_count: u32,
    }

    impl User {
        pub fn new(name: &str, role: Role) -> Self {
            User { name: name.into(), role, login_count: 0 }
        }

        pub fn login(&mut self) -> u32 {
            self.login_count += 1;
            self.login_count
        }
    }

    pub mod registry {
        use super::{Role, User};

        pub struct Registry {
            users: Vec<User>,
        }

        impl Registry {
            pub fn new() -> Self {
                Registry { users: Vec::new() }
            }

            pub fn add(&mut self, u: User) -> Result<usize, String> {
                if self.users.len() >= super::MAX_USERS {
                    return Err(format!("registry full, cannot add {}", u.name));
                }
                if self.users.iter().any(|x| x.name == u.name) {
                    return Err(format!("duplicate user {}", u.name));
                }
                self.users.push(u);
                Ok(self.users.len())
            }

            pub fn find_mut(&mut self, name: &str) -> Option<&mut User> {
                self.users.iter_mut().find(|u| u.name == name)
            }

            pub fn admins(&self) -> Vec<&str> {
                self.users.iter().filter(|u| u.role == Role::Admin).map(|u| u.name.as_str()).collect()
            }
        }
    }
}

use accounts::registry::Registry;
use accounts::{Role, User};

fn main() {
    println!("{}", config::banner("team"));
    let mut reg = Registry::new();
    let candidates = [
        ("ana", Role::Admin),
        ("bo", Role::Member { since: 2019 }),
        ("ana", Role::Guest),
        ("cy", Role::Admin),
        ("di", Role::Guest),
    ];
    for (name, role) in candidates {
        match reg.add(User::new(name, role)) {
            Ok(n) => println!("added {} ({} users)", name, n),
            Err(e) => println!("error: {}", e),
        }
    }
    for _ in 0..2 {
        if let Some(u) = reg.find_mut("bo") {
            let n = u.login();
            println!("{} logins: {}", u.name, n);
        }
    }
    if let Some(u) = reg.find_mut("bo") {
        if let Role::Member { since } = u.role {
            println!("bo member since {}", since);
        }
    }
    println!("admins {:?}, max {}", reg.admins(), config::MAX_USERS);
}
