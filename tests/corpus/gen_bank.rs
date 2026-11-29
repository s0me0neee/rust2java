use std::collections::HashMap;
use std::fmt;

#[derive(Debug, PartialEq)]
enum BankError {
    NoAccount(String),
    Insufficient { need: i128, have: i128 },
    Parse(String),
}

impl fmt::Display for BankError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            BankError::NoAccount(n) => write!(f, "no account '{}'", n),
            BankError::Insufficient { need, have } => write!(f, "need {} but have {}", need, have),
            BankError::Parse(s) => write!(f, "cannot parse {:?}", s),
        }
    }
}

impl From<std::num::ParseIntError> for BankError {
    fn from(e: std::num::ParseIntError) -> Self {
        BankError::Parse(e.to_string())
    }
}

#[derive(Default)]
struct Bank {
    balances: HashMap<String, i128>,
    log: Vec<String>,
}

impl Bank {
    fn deposit(&mut self, who: &str, amount: i128) {
        *self.balances.entry(who.to_string()).or_insert(0) += amount;
        self.log.push(format!("+{} {}", amount, who));
    }

    fn withdraw(&mut self, who: &str, amount: i128) -> Result<i128, BankError> {
        let bal = self.balances.get_mut(who).ok_or_else(|| BankError::NoAccount(who.to_string()))?;
        if *bal < amount {
            return Err(BankError::Insufficient { need: amount, have: *bal });
        }
        *bal -= amount;
        self.log.push(format!("-{} {}", amount, who));
        Ok(*bal)
    }

    fn transfer(&mut self, from: &str, to: &str, amount: i128) -> Result<(), BankError> {
        if !self.balances.contains_key(to) {
            return Err(BankError::NoAccount(to.into()));
        }
        self.withdraw(from, amount)?;
        self.deposit(to, amount);
        Ok(())
    }

    fn apply(&mut self, line: &str) -> Result<String, BankError> {
        let parts: Vec<&str> = line.split_whitespace().collect();
        match parts.as_slice() {
            ["dep", who, amt] => {
                let a: i128 = amt.parse()?;
                self.deposit(who, a);
                Ok(format!("deposited {}", a))
            }
            ["wd", who, amt] => {
                let left = self.withdraw(who, amt.parse()?)?;
                Ok(format!("left {}", left))
            }
            ["tx", from, to, amt] => {
                self.transfer(from, to, amt.parse()?)?;
                Ok("ok".to_string())
            }
            _ => Err(BankError::Parse(line.to_string())),
        }
    }
}

fn main() {
    let mut bank = Bank::default();
    let script = "dep alice 100\ndep bob 5\nwd alice 30\nwd carol 1\ntx alice bob 50\ntx bob alice 500\nwd bob x12\nhello\ndep alice 170141183460469231731687303715884105000";
    for line in script.lines() {
        match bank.apply(line) {
            Ok(msg) => println!("{:<28}| {}", line, msg),
            Err(e) => println!("{:<28}| ERR {}", line, e),
        }
    }
    let mut names: Vec<_> = bank.balances.keys().cloned().collect();
    names.sort();
    for n in &names {
        let b = bank.balances[n];
        println!("{:>6}: {:>12} | {:+} | {:#x}", n, b % 1_000_000, b.signum(), b % 4096);
    }
    let big = bank.balances["alice"];
    println!("alice checked_mul {:?}, overflow {:?}", 2i128.checked_mul(1000), big.checked_mul(2));
    println!("log size {} last {:?}", bank.log.len(), bank.log.last());
    println!("{:08b} {:>8.3} {:^9}| {:e}", 37u8, 3.14159, "mid", 1234.5);
    assert_eq!(bank.withdraw("zed", 1), Err(BankError::NoAccount("zed".into())));
}
